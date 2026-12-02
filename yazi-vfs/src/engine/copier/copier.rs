use std::{io::{self, ErrorKind}, marker::PhantomData, pin::pin, sync::atomic::{AtomicU64, Ordering}, time::Duration};

use futures::TryStreamExt;
use tokio::{io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt}, select, sync::mpsc};
use yazi_fs::{engine::{Attrs, FileBuilder, Transit}, identity::Sameness, stat::{Stat, StatMode}};
use yazi_macro::ok_or_not_found;
use yazi_shared::url::{UrlBuf, UrlCow, UrlLike};
use yazi_shim::tokio::SenderExt;

use super::{CopyStrategy, PER_CHUNK};
use crate::engine::{self, Demand, FileCursor, Resolver, RwFile, Successor};

pub(crate) struct Copier<E> {
	from:    UrlBuf,
	to:      UrlBuf,
	attrs:   Attrs,
	replace: bool,

	acc:     AtomicU64,
	tx:      mpsc::Sender<io::Result<u64>>,
	_engine: PhantomData<fn() -> E>,
}

impl<E: 'static> Copier<E>
where
	Self: CopyStrategy,
{
	pub(crate) fn spawn(from: UrlBuf, to: UrlBuf, attrs: Attrs, replace: bool) -> Transit {
		let (tx, rx) = mpsc::channel(20);
		let copier =
			Self { from, to, attrs, replace, acc: AtomicU64::new(0), tx, _engine: PhantomData };

		Transit::new(rx, tokio::spawn(copier.watch()))
	}

	async fn watch(self) {
		let mut done = pin!(self.work());

		let result = loop {
			select! {
				biased;
				r = &mut done => break r,
				_ = tokio::time::sleep(Duration::from_secs(3)) => self.report().await,
			}
		};

		self.report().await;
		if let Err(e) = result {
			self.tx.send(Err(e)).await.ok();
		}
	}

	async fn report(&self) {
		let n = self.acc.swap(0, Ordering::Relaxed);
		if n > 0 {
			self.tx.send(Ok(n)).await.ok();
		}
	}

	async fn work(&self) -> io::Result<()> {
		// Reject special sources before opening, since opening a FIFO can block indefinitely.
		let mut stat = engine::stat(&self.from).await?;
		stat.mode = self.perm(Self::check_file(stat)?);

		// Prepare the destination.
		let identity = self.prepare().await?;

		// Open the source.
		let src = engine::open(&self.from).await?;
		self.tx.ensure_open()?;

		// If the source and destination are known to be different, copy directly to the destination.
		if identity.is_different() {
			if !self.replace {
				ok_or_not_found!(engine::stat(&self.to).await.and_then(Self::check_file));
			}
			let mut dst = Demand::default()
				.create(true)
				.truncate(true)
				.write(true)
				.attrs(stat.mode)
				.open(&self.to)
				.await?;
			return self.copy_start(src, &mut dst, stat).await;
		}

		// Replace links and unverified aliases only after copying successfully.
		let dst = if self.replace { self.to.as_cow() } else { self.destination().await? };
		let mut successor = Successor::new(&dst).await?;
		self.copy_start(src, &mut successor, stat).await?;
		successor.replace(&dst).await.map(|_| ())
	}

	async fn prepare(&self) -> io::Result<Sameness> {
		let lstat = if self.replace {
			Some(ok_or_not_found!(engine::lstat(&self.to).await, return Ok(Sameness::Unknown)))
		} else {
			None
		};

		// Replace the link itself, but never replace the source entry.
		if lstat.is_some_and(Stat::is_indirect) {
			if ok_or_not_found!(engine::same_entry(&self.from, &self.to).await).is_same() {
				return Err(io::Error::new(ErrorKind::InvalidInput, "Cannot copy a link onto itself"));
			}
			return Ok(Sameness::Unknown);
		}

		// Reject copying a file onto itself, since that can result in data loss.
		let identity = ok_or_not_found!(engine::same_file(&self.from, &self.to).await);
		if identity.is_same() {
			return Err(io::Error::new(ErrorKind::InvalidInput, "Cannot copy a file onto itself"));
		}

		if let Some(st) = lstat {
			Self::check_file(st)?;
			if !st.contains(StatMode::U_WRITE) {
				engine::set_attrs(&self.to, st.mode | StatMode::U_WRITE).await?;
			}
		}

		Ok(identity)
	}

	async fn copy_start(&self, mut src: RwFile, dst: &mut RwFile, stat: Stat) -> io::Result<()> {
		select! {
			biased;
			_ = self.tx.closed() => Err(ErrorKind::Interrupted.into()),
			r = async {
				self.copy(&mut src, dst, stat.len).await?;

				drop(src);
				dst.set_attrs(Attrs { mode: Some(stat.mode), ..self.attrs }).await.ok();

				Ok(())
			} => r,
		}
	}

	pub(crate) async fn copy_default(
		&self,
		src: &mut RwFile,
		dst: &mut RwFile,
		len: u64,
	) -> io::Result<()> {
		if len > 0 && src.random().read() && dst.random().write() {
			self.copy_random(len, src, dst).await
		} else {
			self.copy_sequential(src, dst).await
		}
	}

	async fn copy_sequential(&self, src: &mut RwFile, dst: &mut RwFile) -> io::Result<()> {
		let result = self.copy_buffered(src, dst).await;
		let shutdown = dst.shutdown().await;

		result.and(shutdown)
	}

	async fn copy_random(&self, len: u64, src: &RwFile, dst: &RwFile) -> io::Result<()> {
		dst.set_len(len).await?;

		let chunks = 0..len.div_ceil(PER_CHUNK);
		futures::stream::iter(chunks.map(Ok))
			.try_for_each_concurrent(4, |i| self.copy_chunk(i, len, src, dst))
			.await
	}

	async fn copy_chunk(&self, i: u64, len: u64, src: &RwFile, dst: &RwFile) -> io::Result<()> {
		let offset = i * PER_CHUNK;
		let take = PER_CHUNK.min(len - offset);

		let mut reader = FileCursor::reader(src, offset).await?.take(take);
		let mut writer = FileCursor::writer(dst, offset).await?;

		let result = self.copy_buffered(&mut reader, &mut writer).await;
		let copied = take - reader.limit();
		drop(reader);

		let shutdown = if result.is_err() {
			// Discard unsent buffered bytes on failure, but still finish the underlying write stream.
			writer.get_mut().shutdown().await
		} else {
			writer.shutdown().await
		};
		drop(writer);

		result.and(shutdown)?;
		if copied != take {
			return Err(io::Error::other(format!(
				"short copy for chunk {i}: copied {copied} bytes, expected {take}"
			)));
		}

		Ok(())
	}

	async fn copy_buffered(
		&self,
		src: &mut (impl AsyncRead + Unpin),
		dst: &mut (impl AsyncWrite + Unpin),
	) -> io::Result<()> {
		let mut buf = vec![0; 128 * 1024];

		loop {
			let n = src.read(&mut buf).await?;
			if n == 0 {
				return Ok(());
			}

			dst.write_all(&buf[..n]).await?;
			self.advance(n as u64);
		}
	}

	pub(crate) fn advance(&self, n: u64) { self.acc.fetch_add(n, Ordering::Relaxed); }

	async fn destination(&self) -> io::Result<UrlCow<'_>> {
		let lstat = ok_or_not_found!(engine::lstat(&self.to).await, return Ok(self.to.as_cow()));
		if !lstat.is_indirect() {
			Self::check_file(lstat)?;
			return Ok(self.to.as_cow());
		}

		select! {
			biased;
			_ = self.tx.closed() => Err(ErrorKind::Interrupted.into()),
			r = async {
				let dst = Resolver::new(&self.to).resolve().await?;
				ok_or_not_found!(engine::stat(&dst).await.and_then(Self::check_file));
				Ok(dst)
			} => r,
		}
	}

	fn perm(&self, src: StatMode) -> StatMode { self.attrs.mode.unwrap_or(src).without_setid() }

	fn check_file(stat: Stat) -> io::Result<StatMode> {
		if stat.is_file() {
			Ok(stat.mode)
		} else {
			Err(io::Error::new(ErrorKind::InvalidInput, "Not a regular file"))
		}
	}
}

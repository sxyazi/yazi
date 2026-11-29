use std::io::{self, ErrorKind};

use tokio::{join, select, sync::mpsc};
use yazi_fs::{engine::{Attrs, Engine, Transit}, stat::Stat};
use yazi_macro::ok_or_not_found;
use yazi_shared::{path::PathBufDyn, url::{AsUrl, UrlBuf, UrlLike}};
use yazi_shim::{io::ErrorExt, tokio::SenderExt};

use super::{Engines, engine};
use crate::{Identity, VfsStat};

pub(super) struct Mover {
	from:   UrlBuf,
	to:     UrlBuf,
	attrs:  Attrs,
	follow: bool,

	tx: mpsc::Sender<io::Result<u64>>,
	rx: Option<mpsc::Receiver<io::Result<u64>>>,
}

impl Mover {
	pub(super) fn new(from: UrlBuf, to: UrlBuf, attrs: Attrs, follow: bool) -> Self {
		let (tx, rx) = mpsc::channel(20);

		Self { from, to, attrs, follow, tx, rx: Some(rx) }
	}

	pub(super) fn spawn(mut self) -> Transit {
		let rx = self.rx.take().unwrap();

		let handle = tokio::spawn(async move {
			let result = select! {
				biased;
				_ = self.tx.closed() => return,
				r = self.work() => r,
			};

			if !matches!(result, Ok(0)) {
				self.tx.send(result).await.ok();
			}
		});

		Transit::new(rx, handle)
	}

	async fn work(&self) -> io::Result<u64> {
		if ok_or_not_found!(engine::same_entry(&self.from, &self.to).await).is_same() {
			return Ok(0);
		}

		let lstat = engine::lstat(&self.from).await?;
		self.fallback(lstat).await
	}

	async fn fallback(&self, lstat: Stat) -> io::Result<u64> {
		let stat = self.follow(lstat).await?;
		let remaining = if stat.is_orphan() || (stat.is_indirect() && !self.follow) {
			self.symlink(stat).await.map(|()| stat.len)?
		} else if stat.is_dir() {
			return Err(ErrorKind::IsADirectory.into());
		} else {
			engine::copy(&self.from, &self.to, self.attrs, true).await?.forward(&self.tx).await?;
			0
		};

		self.tx.ensure_open()?;
		if lstat.is_dir_like() {
			engine::remove_dir(&self.from).await?;
		} else {
			engine::remove_file(&self.from).await?;
		}

		Ok(remaining)
	}

	async fn follow(&self, lstat: Stat) -> io::Result<Stat> {
		if self.follow { Stat::from_follow(&self.from, lstat).await } else { Ok(lstat) }
	}

	async fn symlink(&self, stat: Stat) -> io::Result<()> {
		let target = self.link_target().await?;

		self.tx.ensure_open()?;
		if stat.is_dir_like() {
			engine::symlink_dir(&self.to, &target, true).await
		} else {
			engine::symlink_file(&self.to, &target, true).await
		}
	}

	async fn link_target(&self) -> io::Result<PathBufDyn> {
		let src_next = engine::read_link(&self.from).await?;
		let dst_next = self.to.parent().ok_or(ErrorKind::InvalidInput)?.try_join(&src_next)?;

		let (src_final, dst_final) =
			join!(Self::final_target(&self.from), Self::final_target(&dst_next));

		let engine = Engines::new(self.to.as_url()).await?;
		let paths = [Some(dst_next), src_final?, dst_final?];

		if ok_or_not_found!(
			Identity::same_entry_any(&engine, paths.iter().flatten().map(AsUrl::as_url)).await
		)
		.is_same()
		{
			return Err(io::Error::new(
				ErrorKind::InvalidInput,
				"Cannot move a symbolic link onto its target",
			));
		}

		Ok(src_next)
	}

	async fn final_target(url: impl AsUrl) -> io::Result<Option<UrlBuf>> {
		match engine::canonicalize(url).await {
			Ok(p) => Ok(Some(p)),
			Err(e) if e.kind() == ErrorKind::NotFound || e.is_filesystem_loop() => Ok(None),
			Err(e) => Err(e),
		}
	}
}

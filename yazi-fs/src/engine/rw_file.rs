use std::{io::{self, ErrorKind}, ops::Deref, pin::Pin};

use tokio::{fs, io::{AsyncRead, AsyncSeek, AsyncWrite, ReadBuf}};
use yazi_shared::url::{AsUrl, Url, UrlBuf, UrlLike};

use super::FileHandle;
use crate::{file::File, stat::Stat};

pub struct RwFile {
	handle: FileHandle,
	url:    UrlBuf,
}

impl Deref for RwFile {
	type Target = FileHandle;

	fn deref(&self) -> &Self::Target { &self.handle }
}

impl From<RwFile> for tokio::fs::File {
	fn from(file: RwFile) -> Self { file.handle.tokio }
}

impl AsUrl for RwFile {
	fn as_url(&self) -> Url<'_> { self.url.as_url() }
}

impl UrlLike for RwFile {}

impl RwFile {
	pub(crate) fn new(tokio: fs::File, url: impl Into<UrlBuf>) -> Self {
		Self { handle: FileHandle::new(tokio), url: url.into() }
	}

	pub async fn create<U>(url: U) -> io::Result<Self>
	where
		U: AsUrl,
	{
		let url = url.as_url();
		let path = url
			.as_local()
			.ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, format!("Not a local URL: {url}")))?;

		Ok(Self::new(fs::File::create(path).await?, url))
	}

	pub async fn create_new<U>(url: U) -> io::Result<Self>
	where
		U: AsUrl,
	{
		let url = url.as_url();
		let path = url
			.as_local()
			.ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, format!("Not a local URL: {url}")))?;

		Ok(Self::new(fs::File::create_new(path).await?, url))
	}

	pub async fn stat(&self) -> io::Result<Stat> {
		Ok(Stat::new(self.name().unwrap_or_default(), self.handle.metadata().await?))
	}

	pub fn into_url(self) -> UrlBuf { self.url }

	pub async fn into_file(self) -> io::Result<File> {
		let stat = self.stat().await?;

		Ok(File { url: self.url, stat, extra: Default::default() })
	}
}

impl AsyncRead for RwFile {
	fn poll_read(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &mut ReadBuf<'_>,
	) -> std::task::Poll<io::Result<()>> {
		Pin::new(&mut self.handle.tokio).poll_read(cx, buf)
	}
}

impl AsyncSeek for RwFile {
	fn start_seek(mut self: Pin<&mut Self>, position: io::SeekFrom) -> io::Result<()> {
		Pin::new(&mut self.handle.tokio).start_seek(position)
	}

	fn poll_complete(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<io::Result<u64>> {
		Pin::new(&mut self.handle.tokio).poll_complete(cx)
	}
}

impl AsyncWrite for RwFile {
	fn poll_write(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		buf: &[u8],
	) -> std::task::Poll<io::Result<usize>> {
		Pin::new(&mut self.handle.tokio).poll_write(cx, buf)
	}

	fn poll_flush(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<io::Result<()>> {
		Pin::new(&mut self.handle.tokio).poll_flush(cx)
	}

	fn poll_shutdown(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
	) -> std::task::Poll<io::Result<()>> {
		Pin::new(&mut self.handle.tokio).poll_shutdown(cx)
	}

	fn poll_write_vectored(
		mut self: Pin<&mut Self>,
		cx: &mut std::task::Context<'_>,
		bufs: &[io::IoSlice<'_>],
	) -> std::task::Poll<io::Result<usize>> {
		Pin::new(&mut self.handle.tokio).poll_write_vectored(cx, bufs)
	}

	fn is_write_vectored(&self) -> bool { self.handle.is_write_vectored() }
}

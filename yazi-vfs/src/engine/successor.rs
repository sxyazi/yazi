use std::{io, ops::{Deref, DerefMut}};

use scopeguard::{ScopeGuard, guard};
use yazi_fs::{engine::FileBuilder, stat::StatMode};
use yazi_shared::url::{AsUrl, Url, UrlBuf, UrlLike};

use super::{Demand, RwFile, engine};
use crate::unique_file_with;

pub struct Successor {
	// Drop the file before scheduling removal.
	file: RwFile,
	url:  ScopeGuard<UrlBuf, fn(UrlBuf)>,
}

impl Deref for Successor {
	type Target = RwFile;

	fn deref(&self) -> &Self::Target { &self.file }
}

impl DerefMut for Successor {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.file }
}

impl AsUrl for Successor {
	fn as_url(&self) -> Url<'_> { self.url.as_url() }
}

impl UrlLike for Successor {}

impl Successor {
	pub async fn new(to: impl AsUrl) -> io::Result<Self> {
		let sib = yazi_fs::engine::Successor::sibling(to)?;

		let (url, file) = unique_file_with(sib, async |u| {
			Demand::default()
				.create_new(true)
				.write(true)
				.attrs(StatMode::T_FILE | StatMode::U_READ | StatMode::U_WRITE) // 0o600
				.open(u)
				.await
		})
		.await?;

		Ok(Self {
			file,
			url: guard(url, |u| {
				tokio::spawn(async move { _ = engine::remove_file(u).await });
			}),
		})
	}

	pub async fn replace(self, to: impl AsUrl) -> io::Result<UrlBuf> {
		let Self { file, url } = self;
		drop(file);

		let to = engine::rename(&*url, to).await?;
		ScopeGuard::into_inner(url);

		Ok(to)
	}
}

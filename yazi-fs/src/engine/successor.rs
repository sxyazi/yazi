#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::{fs::{self, File, OpenOptions}, io::{self, ErrorKind}, ops::{Deref, DerefMut}};

use scopeguard::{ScopeGuard, guard};
use yazi_shared::url::{AsUrl, Url, UrlBuf, UrlLike};

use crate::unique_file;

pub struct Successor {
	// Close the file before removing its path.
	file: File,
	url:  ScopeGuard<UrlBuf, fn(UrlBuf)>,
}

impl Deref for Successor {
	type Target = File;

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
	pub fn new(to: impl AsUrl) -> io::Result<Self> {
		let sib = Self::sibling(to)?;

		let spec = sib.spec();
		let path = sib.into_local().ok_or(ErrorKind::InvalidInput)?;

		let (path, file) = unique_file(path, &Self::options())?;
		let url = UrlBuf::try_from((spec, path.into())).map_err(io::Error::other)?;

		Ok(Self { file, url: guard(url, |u| _ = u.into_local().map(fs::remove_file)) })
	}

	pub fn replace(self, to: impl Into<UrlBuf>) -> io::Result<UrlBuf> {
		let Self { file, url } = self;
		drop(file);

		let to = to.into();
		fs::rename(
			url.as_local().ok_or(ErrorKind::InvalidInput)?,
			to.as_local().ok_or(ErrorKind::InvalidInput)?,
		)?;

		ScopeGuard::into_inner(url);
		Ok(to)
	}

	pub fn sibling(to: impl AsUrl) -> io::Result<UrlBuf> {
		let to = to.as_url();
		let parent = to.parent().ok_or(ErrorKind::InvalidInput)?;
		Ok(parent.try_join(format!(".{:x}.yazitmp", rand::random::<u64>()))?)
	}

	fn options() -> OpenOptions {
		let mut options = OpenOptions::new();
		options.write(true);
		#[cfg(unix)]
		options.mode(0o600);
		options
	}
}

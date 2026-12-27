use yazi_config::LAYOUT;
use yazi_fs::{FsHash64, file::{File, FileSig}};
use yazi_shared::{id::Id, url::AsUrl};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewSig {
	pub url:  Id,
	pub file: Id,
	pub skip: usize,
}

impl PreviewSig {
	pub fn new(file: &File, mime: &str, skip: usize) -> Self {
		let area = LAYOUT.get().preview;
		Self { url: file.url.hash_id(), file: (FileSig(file), mime, area).hash_id(), skip }
	}

	pub fn same_url(&self, url: impl AsUrl) -> bool { self.url == url.as_url().hash_id() }

	pub fn same_file(&self, file: &File, mime: &str) -> bool {
		*self == Self::new(file, mime, self.skip)
	}
}

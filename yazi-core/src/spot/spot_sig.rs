use std::hash::{BuildHasher, Hash, Hasher};

use yazi_fs::file::{File, FileSig};
use yazi_shared::id::Id;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SpotSig {
	pub files: Id,
	pub skip:  usize,
}

impl SpotSig {
	pub fn new(files: &[File], mime: &str, skip: usize) -> Self {
		let mut h = foldhash::fast::FixedState::default().build_hasher();
		for file in files {
			FileSig(file).metadata().hash(&mut h);
		}
		mime.hash(&mut h);
		Self { files: h.finish().into(), skip }
	}
}

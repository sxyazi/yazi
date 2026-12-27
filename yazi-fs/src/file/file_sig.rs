use std::{hash::{Hash, Hasher}, ops::Deref};

use yazi_shared::url::Url;

use crate::{file::File, stat::StatSig};

#[derive(Clone, Copy, Debug)]
pub struct FileSig<'a>(pub &'a File);

impl Deref for FileSig<'_> {
	type Target = File;

	fn deref(&self) -> &Self::Target { self.0 }
}

impl FileSig<'_> {
	pub fn metadata(&self) -> (StatSig, Option<Url<'_>>, Option<StatSig>) {
		(
			StatSig(self.stat),
			self.extra.backing().map(Url::regular),
			self.is_link().then(|| StatSig(self.lstat())),
		)
	}
}

impl Hash for FileSig<'_> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		let (stat, backing, lstat) = self.metadata();
		self.url.hash(state);

		stat.hash(state);
		if let Some(backing) = backing {
			backing.hash(state);
		}
		if let Some(lstat) = lstat {
			lstat.hash(state);
		}
	}
}

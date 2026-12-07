use hashbrown::{HashMap, hash_map::IntoIter};
use yazi_fs::file::File;
use yazi_shared::{path::PathBufDyn, url::{AsUrl, UrlBuf, UrlMapExt}};

use super::Patch;

#[derive(Default)]
pub(crate) struct Patches(HashMap<UrlBuf, Patch>);

impl Patches {
	pub(crate) fn upsert<U, P>(&mut self, dir: U, key: P, file: File)
	where
		U: AsUrl,
		P: Into<PathBufDyn>,
	{
		if !file.key().is_empty() {
			self.0.get_or_insert_default(dir).upserts.insert(key.into(), file);
		}
	}

	pub(crate) fn delete<U, P>(&mut self, dir: U, key: P)
	where
		U: AsUrl,
		P: Into<PathBufDyn>,
	{
		self.0.get_or_insert_default(dir).deletes.insert(key.into());
	}
}

impl IntoIterator for Patches {
	type IntoIter = IntoIter<UrlBuf, Patch>;
	type Item = (UrlBuf, Patch);

	fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}

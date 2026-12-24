use std::ops::Deref;

use hashbrown::HashSet;
use yazi_dds::Pubsub;
use yazi_fs::file::{File, FileCov};
use yazi_macro::log_if_err;
use yazi_shared::url::{AsUrl, Url, UrlCov, UrlLike};
use yazi_shim::indexmap::IndexSet;

#[derive(Debug, Default)]
pub struct Yanked {
	pub cut: bool,
	files:   IndexSet<FileCov>,

	version:  u64,
	revision: u64,
}

impl Deref for Yanked {
	type Target = IndexSet<FileCov>;

	fn deref(&self) -> &Self::Target { &self.files }
}

impl Yanked {
	pub fn new(cut: bool, files: IndexSet<FileCov>) -> Self {
		Self { cut, files, ..Default::default() }
	}

	pub fn from_files(cut: bool, files: impl IntoIterator<Item = impl Into<FileCov>>) -> Self {
		Self::new(cut, files.into_iter().map(Into::into).collect())
	}

	pub(crate) fn files(&self) -> impl Iterator<Item = &File> { self.files.iter().map(|f| &f.0) }

	pub fn urls(&self) -> impl Iterator<Item = Url<'_>> { self.files().map(File::as_url) }

	pub fn remove_many<'a, I, T>(&mut self, urls: I)
	where
		I: IntoIterator<Item = T>,
		T: Into<UrlCov<'a>>,
	{
		let urls: HashSet<_> = urls.into_iter().map(Into::into).collect();
		if urls.is_empty() {
			return;
		}

		let old = self.files.len();
		self.files.retain(|f| !urls.contains(&UrlCov::new(&f.url)));
		self.revision += (old != self.files.len()) as u64;
	}

	pub fn clear(&mut self) {
		if self.files.is_empty() {
			return;
		}

		self.files.clear();
		self.revision += 1;
	}

	pub fn contains<'a>(&self, url: impl Into<Url<'a>>) -> bool {
		self.files.contains(&UrlCov::new(url))
	}

	pub fn contains_in(&self, dir: impl AsUrl) -> bool {
		let dir = dir.as_url();

		self.files.iter().any(|f| {
			let mut it = f.components();
			it.next_back().is_some()
				&& it.covariant(&dir.components())
				&& f.parent().is_some_and(|p| p == dir)
		})
	}

	pub(crate) fn upsert(&mut self, file: &File) {
		if self.files.replace(file.into()).is_none() {
			self.revision += 1;
		}
	}

	pub fn catchup_revision(&mut self, force: bool) -> bool {
		if self.version == self.revision && !force {
			return false;
		}

		self.version = self.revision;
		log_if_err!(Pubsub::pub_after_yank(self.cut, &self.files));
		true
	}
}

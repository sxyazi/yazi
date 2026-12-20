use std::{ops::Deref, path::{Path, PathBuf}, sync::Arc};

use hashbrown::HashMap;
use parking_lot::Mutex;
use yazi_shared::url::AsUrl;

#[derive(Clone, Default)]
pub struct Batcher {
	pending: Arc<Mutex<HashMap<PathBuf, Option<bool>>>>,
}

impl Deref for Batcher {
	type Target = Mutex<HashMap<PathBuf, Option<bool>>>;

	fn deref(&self) -> &Self::Target { &self.pending }
}

impl Batcher {
	pub fn prime<'a>(&'a self, target: &'a Path) -> BatchGuard<'a> {
		self.lock().insert(target.to_owned(), None);

		BatchGuard { batcher: self, target: Some(target) }
	}

	pub fn decide<T>(&self, target: T, decision: bool)
	where
		T: AsUrl,
	{
		let Some(path) = target.as_url().as_local() else { return };
		if let Some(value) = self.lock().get_mut(path) {
			value.get_or_insert(decision);
		}
	}
}

// --- BatchGuard
#[must_use]
pub struct BatchGuard<'a> {
	batcher: &'a Batcher,
	target:  Option<&'a Path>,
}

impl BatchGuard<'_> {
	pub fn finish(mut self) -> Option<bool> { self.drain() }

	fn drain(&mut self) -> Option<bool> {
		let target = self.target.take()?;
		self.batcher.lock().remove(target).flatten()
	}
}

impl Drop for BatchGuard<'_> {
	fn drop(&mut self) { self.drain(); }
}

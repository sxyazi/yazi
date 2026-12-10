use std::hash::BuildHasher;

use hashbrown::{HashMap, hash_map::EntryRef};

use crate::path::{DynPath, PathBufDyn, PathDyn};

// --- PathOptionExt
pub trait PathOptionExt {
	fn as_dyn_path(&self) -> Option<PathDyn<'_>>;
}

impl PathOptionExt for Option<PathBufDyn> {
	fn as_dyn_path(&self) -> Option<PathDyn<'_>> { self.as_ref().map(DynPath::dyn_path) }
}

// --- PathMapExt
pub trait PathMapExt<V> {
	fn get_or_insert_default(&mut self, path: PathDyn<'_>) -> &mut V
	where
		V: Default;
}

impl<V, S> PathMapExt<V> for HashMap<PathBufDyn, V, S>
where
	S: BuildHasher,
{
	fn get_or_insert_default(&mut self, path: PathDyn<'_>) -> &mut V
	where
		V: Default,
	{
		match self.entry_ref(&path) {
			EntryRef::Occupied(oe) => oe.into_mut(),
			EntryRef::Vacant(ve) => ve.insert_with_key(path.to_owned(), Default::default()),
		}
	}
}

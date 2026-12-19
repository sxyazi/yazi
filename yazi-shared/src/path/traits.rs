use std::hash::BuildHasher;

use hashbrown::{HashMap, hash_map::EntryRef};

use crate::path::{DynPath, PathBufDyn, PathDyn};

// --- PathOpt
pub trait PathOpt {
	fn as_dyn_path(&self) -> Option<PathDyn<'_>>;

	fn into_dyn_path(self) -> Option<PathBufDyn>;

	fn to_dyn_path(&self) -> Option<PathBufDyn> { self.as_dyn_path().map(PathDyn::to_owned) }
}

impl<T: DynPath + Into<PathBufDyn>> PathOpt for Option<T> {
	fn as_dyn_path(&self) -> Option<PathDyn<'_>> { self.as_ref().map(DynPath::dyn_path) }

	fn into_dyn_path(self) -> Option<PathBufDyn> { self.map(Into::into) }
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

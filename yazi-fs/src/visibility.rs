use std::mem;

use hashbrown::HashMap;
use yazi_shared::path::PathBufDyn;

use crate::{Filter, file::File, files::Files};

#[derive(Default)]
pub(super) struct Visibility {
	pub(super) filter: Option<Filter>,
	hidden:            bool,
}

impl Visibility {
	pub(super) fn new(hidden: bool) -> Self { Self { hidden, ..Default::default() } }

	pub(super) fn split(&self, mut files: Files, hidden: &mut Files) -> Files {
		files.retain(|f| !f.key().is_empty());

		if !self.is_unrestricted() {
			hidden.extend(files.extract_if(.., |f| !self.visible(f)));
		}

		files
	}

	pub(super) fn replace_filter(&mut self, new: Option<Filter>) -> Option<Filter> {
		mem::replace(&mut self.filter, new)
	}

	pub(super) fn replace_hidden(&mut self, new: bool) -> bool { mem::replace(&mut self.hidden, new) }

	pub(super) fn extract_hidden(
		&self,
		files: &mut HashMap<PathBufDyn, File>,
	) -> HashMap<PathBufDyn, File> {
		if self.is_unrestricted() {
			HashMap::new()
		} else {
			files.extract_if(|_, f| !self.visible(f)).collect()
		}
	}

	#[inline(always)]
	pub(super) fn visible(&self, file: &File) -> bool {
		(!file.is_hidden() || self.hidden) && self.filter.as_ref().is_none_or(|f| f.matches(file.urn()))
	}

	pub(super) fn is_unrestricted(&self) -> bool { self.hidden && self.filter.is_none() }
}

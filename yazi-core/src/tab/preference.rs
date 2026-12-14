use std::sync::Arc;

use yazi_config::YAZI;
use yazi_fs::sorter::FilesSorter;

#[derive(Clone, PartialEq)]
pub struct Preference {
	// Display
	pub name:        String,
	pub linemode:    Arc<String>,
	pub show_hidden: bool,

	// Sorting
	pub sorter: FilesSorter,
}

impl Default for Preference {
	fn default() -> Self {
		Self {
			// Display
			name:        String::new(),
			linemode:    YAZI.mgr.linemode.load_full(),
			show_hidden: YAZI.mgr.show_hidden.get(),

			// Sorting
			sorter: FilesSorter {
				by:        YAZI.mgr.sort_by.get(),
				sensitive: YAZI.mgr.sort_sensitive.get(),
				reverse:   YAZI.mgr.sort_reverse.get(),
				dir_first: YAZI.mgr.sort_dir_first.get(),
				translit:  YAZI.mgr.sort_translit.get(),
				fallback:  YAZI.mgr.sort_fallback.get(),
				stamp:     Default::default(),
			},
		}
	}
}

use serde::{Deserialize, Serialize};
use strum::{EnumString, IntoStaticStr};

use super::FilesSorter;

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SortOptions {
	#[serde(alias = "0")]
	pub by:        Option<SortBy>,
	pub reverse:   Option<bool>,
	#[serde(alias = "dir-first")]
	pub dir_first: Option<bool>,
	pub sensitive: Option<bool>,
	pub translit:  Option<bool>,
	pub fallback:  Option<SortFallback>,
}

impl SortOptions {
	pub fn propose(&self, sorter: FilesSorter) -> Option<FilesSorter> {
		if *self == Self::default() {
			return None;
		}

		Some(FilesSorter {
			by:        self.by.unwrap_or(sorter.by),
			sensitive: self.sensitive.unwrap_or(sorter.sensitive),
			reverse:   self.reverse.unwrap_or(sorter.reverse),
			dir_first: self.dir_first.unwrap_or(sorter.dir_first),
			translit:  self.translit.unwrap_or(sorter.translit),
			fallback:  self.fallback.unwrap_or(sorter.fallback),
			stamp:     FilesSorter::next_stamp(),
		})
	}
}

#[derive(
	Clone, Copy, Debug, Default, Deserialize, EnumString, Eq, IntoStaticStr, PartialEq, Serialize,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum SortBy {
	#[default]
	None,
	Mtime,
	Btime,
	Extension,
	Alphabetical,
	Natural,
	Size,
	Random,
	Custom,
}

#[derive(
	Clone, Copy, Debug, Default, Deserialize, EnumString, Eq, IntoStaticStr, PartialEq, Serialize,
)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum SortFallback {
	#[default]
	Alphabetical,
	Natural,
}

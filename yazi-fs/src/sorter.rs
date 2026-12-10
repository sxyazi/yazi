use std::{borrow::Cow, cmp::Ordering};

use hashbrown::HashMap;
use rand::{Rng, make_rng, rngs::SmallRng};
use unicode_normalization::UnicodeNormalization;
use yazi_shared::{natsort, path::PathBufDyn, translit::Transliterator, url::UrlLike};

use crate::{SortBy, SortFallback, file::File};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FilesSorter {
	pub by: SortBy,
	pub sensitive: bool,
	pub reverse: bool,
	pub dir_first: bool,
	pub translit: bool,
	pub fallback: SortFallback,
}

impl FilesSorter {
	pub(super) fn sort(
		&self,
		items: &mut [File],
		sizes: &HashMap<PathBufDyn, u64>,
		ranks: &HashMap<PathBufDyn, i64>,
	) {
		if items.is_empty() {
			return;
		}

		macro_rules! promote {
			($a:ident, $b:ident) => {
				if self.dir_first {
					match $b.is_dir().cmp(&$a.is_dir()) {
						Ordering::Equal => {}
						not_eq => return not_eq,
					}
				}
			};
		}

		match self.by {
			SortBy::None => {}
			SortBy::Mtime => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				self.fallback(a, b, self.cmp(a.mtime, b.mtime))
			}),
			SortBy::Btime => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				self.fallback(a, b, self.cmp(a.btime, b.btime))
			}),
			SortBy::Extension => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				let aa = a.ext().filter(|_| a.is_file());
				let bb = b.ext().filter(|_| b.is_file());
				let ord = if self.sensitive {
					self.cmp(aa, bb)
				} else {
					self.cmp_insensitive(
						aa.map_or(&[], |s| s.encoded_bytes()),
						bb.map_or(&[], |s| s.encoded_bytes()),
					)
				};
				self.fallback(a, b, ord)
			}),
			SortBy::Alphabetical => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				self.fallback(a, b, self.sort_alphabetically(a, b))
			}),
			SortBy::Natural => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				self.fallback(a, b, self.sort_naturally(a, b))
			}),
			SortBy::Size => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				let aa = if a.is_dir() { sizes.get(&a.key()).copied() } else { None };
				let bb = if b.is_dir() { sizes.get(&b.key()).copied() } else { None };
				self.fallback(a, b, self.cmp(aa.unwrap_or(a.len), bb.unwrap_or(b.len)))
			}),
			SortBy::Random => {
				let mut rng = make_rng::<SmallRng>();
				items.sort_unstable_by(|a, b| {
					promote!(a, b);
					self.cmp(rng.next_u64(), rng.next_u64())
				})
			}
			SortBy::Custom => items.sort_unstable_by(|a, b| {
				promote!(a, b);
				let aa = ranks.get(&a.key()).copied().unwrap_or_default();
				let bb = ranks.get(&b.key()).copied().unwrap_or_default();
				self.fallback(a, b, self.cmp(aa, bb))
			}),
		}
	}

	#[inline(always)]
	fn sort_alphabetically(&self, a: &File, b: &File) -> Ordering {
		let (aa, bb) = normalized(a.urn().encoded_bytes(), b.urn().encoded_bytes());
		if self.sensitive {
			self.cmp(aa.as_bytes(), bb.as_bytes())
		} else {
			self.cmp_insensitive(aa.as_bytes(), bb.as_bytes())
		}
	}

	#[inline(always)]
	fn sort_naturally(&self, a: &File, b: &File) -> Ordering {
		let (aa, bb) = normalized(a.urn().encoded_bytes(), b.urn().encoded_bytes());
		let ordering = if self.translit {
			natsort(
				aa.as_bytes().transliterate().as_bytes(),
				bb.as_bytes().transliterate().as_bytes(),
				!self.sensitive,
			)
		} else {
			natsort(aa.as_bytes(), bb.as_bytes(), !self.sensitive)
		};

		if self.reverse { ordering.reverse() } else { ordering }
	}

	#[inline(always)]
	fn fallback(&self, a: &File, b: &File, ord: Ordering) -> Ordering {
		if ord != Ordering::Equal {
			return ord;
		}

		match self.fallback {
			SortFallback::Alphabetical => self.cmp(a.urn().encoded_bytes(), b.urn().encoded_bytes()),
			SortFallback::Natural => {
				let ord = natsort(a.urn().encoded_bytes(), b.urn().encoded_bytes(), false);
				if self.reverse { ord.reverse() } else { ord }
			}
		}
	}

	#[inline(always)]
	fn cmp<T: Ord>(&self, a: T, b: T) -> Ordering {
		if self.reverse { b.cmp(&a) } else { a.cmp(&b) }
	}

	#[inline(always)]
	fn cmp_insensitive(&self, a: &[u8], b: &[u8]) -> Ordering {
		let l = a.len().min(b.len());
		let (lhs, rhs) = if self.reverse { (&b[..l], &a[..l]) } else { (&a[..l], &b[..l]) };

		for i in 0..l {
			match lhs[i].to_ascii_lowercase().cmp(&rhs[i].to_ascii_lowercase()) {
				Ordering::Equal => {}
				not_eq => return not_eq,
			}
		}

		if self.reverse { b.len().cmp(&a.len()) } else { a.len().cmp(&b.len()) }
	}
}

/// Normalize both names to NFC so canonically equivalent filenames sort as one
/// sequence instead of being split by their on-disk normalization.
fn normalized<'a>(a: &'a [u8], b: &'a [u8]) -> (Cow<'a, str>, Cow<'a, str>) {
	fn one(s: &[u8]) -> Cow<'_, str> {
		if s.is_ascii() {
			Cow::Borrowed(std::str::from_utf8(s).expect("ASCII is valid UTF-8"))
		} else {
			String::from_utf8_lossy(s).nfc().collect::<String>().into()
		}
	}
	(one(a), one(b))
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::file::File;

	fn file(name: &str) -> File {
		File::from_dummy(std::path::PathBuf::from(format!("/tmp/{name}")), None)
	}

	fn names(items: &[File]) -> Vec<String> {
		items.iter().map(|f| f.name().unwrap().to_string_lossy().into_owned()).collect()
	}

	#[test]
	fn sorts_canonically_equivalent_names_together() {
		let mut items = vec![
			file("e\u{301}a.txt"), // NFD: e + combining acute
			file("f.txt"),
			file("\u{e9}.txt"), // NFC
		];
		let sorter = FilesSorter { by: SortBy::Alphabetical, ..Default::default() };
		sorter.sort(&mut items, &Default::default(), &Default::default());

		let names = names(&items);
		let nfc = names.iter().position(|n| n == "\u{e9}.txt").unwrap();
		let nfd = names.iter().position(|n| n == "e\u{301}a.txt").unwrap();
		assert_eq!(nfc.abs_diff(nfd), 1, "names: {names:?}");
	}
}

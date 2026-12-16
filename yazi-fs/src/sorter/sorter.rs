use std::{borrow::Cow, cmp::Ordering};

use hashbrown::HashMap;
use rand::{Rng, make_rng, rngs::SmallRng};
use unicode_normalization::UnicodeNormalization;
use yazi_shared::{id::{Id, Ids}, natsort, path::PathBufDyn, translit::Transliterator, url::UrlLike};

use super::{SortBy, SortFallback};
use crate::file::File;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FilesSorter {
	pub by:        SortBy,
	pub sensitive: bool,
	pub reverse:   bool,
	pub dir_first: bool,
	pub translit:  bool,
	pub fallback:  SortFallback,
	pub stamp:     Id,
}

/// NFC-normalize a name before comparing it, so canonically equivalent names
/// ("é" as one code point vs "e" + combining accent) sort next to each other
/// instead of by their bytes, which is what the old comparison did.
fn nfc(bytes: &[u8]) -> Cow<'_, [u8]> {
	let Ok(s) = std::str::from_utf8(bytes) else { return Cow::Borrowed(bytes) };
	let nfc: String = s.nfc().collect();
	if nfc.as_bytes() == bytes { Cow::Borrowed(bytes) } else { Cow::Owned(nfc.into_bytes()) }
}

fn compare_names(a: &[u8], b: &[u8], sensitive: bool, reverse: bool) -> Ordering {
	if reverse {
		return compare_names(b, a, sensitive, false);
	}

	let a = nfc(a);
	let b = nfc(b);

	if sensitive { a.as_ref().cmp(b.as_ref()) } else { cmp_insensitive(&a, &b) }
}

#[inline(always)]
fn cmp_insensitive(a: &[u8], b: &[u8]) -> Ordering {
	let l = a.len().min(b.len());

	for i in 0..l {
		match a[i].to_ascii_lowercase().cmp(&b[i].to_ascii_lowercase()) {
			Ordering::Equal => {}
			not_eq => return not_eq,
		}
	}

	a.len().cmp(&b.len())
}

impl FilesSorter {
	pub(crate) fn sort(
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

	pub(crate) fn update(&mut self, sorter: Self) -> bool {
		if sorter.stamp < self.stamp {
			return false;
		}

		let changed = *self != Self { stamp: self.stamp, ..sorter };
		*self = sorter;
		changed
	}

	pub fn next_stamp() -> Id {
		static IDS: Ids = Ids::new();

		IDS.next()
	}

	#[inline(always)]
	fn sort_alphabetically(&self, a: &File, b: &File) -> Ordering {
		compare_names(a.urn().encoded_bytes(), b.urn().encoded_bytes(), self.sensitive, self.reverse)
	}

	#[inline(always)]
	fn sort_naturally(&self, a: &File, b: &File) -> Ordering {
		let a = nfc(a.urn().encoded_bytes());
		let b = nfc(b.urn().encoded_bytes());
		let ordering = if self.translit {
			natsort(
				a.as_ref().transliterate().as_bytes(),
				b.as_ref().transliterate().as_bytes(),
				!self.sensitive,
			)
		} else {
			natsort(&a, &b, !self.sensitive)
		};

		if self.reverse { ordering.reverse() } else { ordering }
	}

	#[inline(always)]
	fn fallback(&self, a: &File, b: &File, ord: Ordering) -> Ordering {
		if ord != Ordering::Equal {
			return ord;
		}

		match self.fallback {
			SortFallback::Alphabetical => compare_names(
				a.urn().encoded_bytes(),
				b.urn().encoded_bytes(),
				self.sensitive,
				self.reverse,
			),
			SortFallback::Natural => {
				let a = nfc(a.urn().encoded_bytes());
				let b = nfc(b.urn().encoded_bytes());
				let ord = natsort(&a, &b, false);
				if self.reverse { ord.reverse() } else { ord }
			}
		}
	}

	/// NFC-normalize a name before comparing it, so canonically equivalent names
	/// ("é" as one code point vs "e" + combining accent) sort next to each other
	/// instead of by their bytes, which is what the old comparison did.
	#[inline(always)]
	fn cmp<T: Ord>(&self, a: T, b: T) -> Ordering { if self.reverse { b.cmp(&a) } else { a.cmp(&b) } }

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

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn canonically_equivalent_names_compare_equal() {
		let nfc = "\u{e9}";
		let nfd = "e\u{301}";

		assert_eq!(compare_names(nfc.as_bytes(), nfd.as_bytes(), false, false), Ordering::Equal);
		assert_eq!(compare_names(nfd.as_bytes(), nfc.as_bytes(), true, false), Ordering::Equal);
	}

	#[test]
	fn decomposed_names_sort_next_to_their_composed_ones() {
		// Repro from #4539: "éa.txt" is NFD while "é.txt" is NFC, and the old
		// byte comparison put them far apart (éa before f, before é).
		let nfc_e = "\u{e9}";
		let nfd_e = "e\u{301}";
		let nfc_ga = "\u{ac00}";
		let nfd_ga = "\u{1100}\u{1161}";
		let nfd_da = "\u{1102}\u{1161}";

		let mut files = vec![
			format!("{nfd_e}a.txt"),
			"f.txt".to_string(),
			format!("{nfc_e}.txt"),
			format!("{nfd_ga}a.txt"),
			format!("{nfd_da}.txt"),
			format!("{nfc_ga}.txt"),
		];
		files.sort_by(|a, b| compare_names(a.as_bytes(), b.as_bytes(), false, false));

		assert_eq!(
			files,
			vec![
				"f.txt".to_string(),
				format!("{nfc_e}.txt"),
				format!("{nfd_e}a.txt"),
				format!("{nfc_ga}.txt"),
				format!("{nfd_ga}a.txt"),
				format!("{nfd_da}.txt"),
			],
			"each decomposed name must land next to its composed one"
		);
	}

	#[test]
	fn reverse_sorts_the_opposite_way() {
		let names = ["b.txt", "a.txt", "c.txt", "d.txt"];

		let mut asc = names.to_vec();
		asc.sort_by(|a, b| compare_names(a.as_bytes(), b.as_bytes(), false, false));

		let mut desc = names.to_vec();
		desc.sort_by(|a, b| compare_names(a.as_bytes(), b.as_bytes(), false, true));

		assert_eq!(desc, asc.into_iter().rev().collect::<Vec<_>>());
	}
}

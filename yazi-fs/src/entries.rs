use std::{mem, ops::{Deref, DerefMut, Not}};

use hashbrown::{HashMap, HashSet};
use yazi_shared::{id::Id, path::{PathBufDyn, PathDyn, PathLike}};

use super::{FilesSorter, Filter};
use crate::{SortBy, file::File, files::Files, op::{FILES_TICKET, FilesCause}};

#[derive(Default)]
pub struct Entries {
	hidden:       Files,
	items:        Files,
	ticket:       Id,
	pub version:  u64,
	pub revision: u64,
	pub cause:    FilesCause,

	pub sizes: HashMap<PathBufDyn, u64>,
	pub ranks: HashMap<PathBufDyn, i64>,

	sorter:      FilesSorter,
	filter:      Option<Filter>,
	show_hidden: bool,
}

impl Deref for Entries {
	type Target = Files;

	fn deref(&self) -> &Self::Target { &self.items }
}

impl DerefMut for Entries {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.items }
}

impl Entries {
	pub fn new(show_hidden: bool) -> Self { Self { show_hidden, ..Default::default() } }

	pub fn update_full(&mut self, files: Files) {
		self.ticket = FILES_TICKET.next();

		let (hidden, items) = self.split_files(files);
		if !(items.is_empty() && self.items.is_empty()) {
			self.bump_revision(1, FilesCause::Full);
		}

		(self.hidden, self.items) = (hidden, items);
	}

	pub fn update_part(&mut self, files: Files, ticket: Id) {
		if !files.is_empty() {
			if ticket != self.ticket {
				return;
			}

			let (hidden, items) = self.split_files(files);
			if !items.is_empty() {
				self.bump_revision(1, FilesCause::Part);
			}

			self.hidden.extend(hidden);
			self.items.extend(items);
			return;
		}

		self.ticket = ticket;
		self.hidden.clear();
		if !self.items.is_empty() {
			self.bump_revision(1, FilesCause::Part);
			self.items.clear();
		}
	}

	pub fn update_size(&mut self, sizes: HashMap<PathBufDyn, u64>) {
		self.sizes.reserve(if self.sizes.is_empty() { sizes.len() } else { sizes.len().div_ceil(2) });

		let mut changed = false;
		for (key, size) in sizes {
			if !key.is_empty() {
				changed |= self.sizes.insert(key, size) != Some(size);
			}
		}

		if changed && self.sorter.by == SortBy::Size {
			self.bump_revision(1, FilesCause::Size);
		}
	}

	pub fn update_rank(&mut self, mut ranks: HashMap<PathBufDyn, i64>) {
		let mut changed = false;

		if self.ranks.is_empty() {
			ranks.retain(|key, rank| *rank != 0 && !key.is_empty());
			(changed, self.ranks) = (!ranks.is_empty(), mem::take(&mut ranks));
		}

		for (key, rank) in ranks {
			if key.is_empty() {
				continue;
			}

			changed |= if rank == 0 {
				self.ranks.remove(&key).is_some()
			} else {
				self.ranks.insert(key, rank) != Some(rank)
			};
		}

		if changed && self.sorter.by == SortBy::Custom {
			self.bump_revision(1, FilesCause::Rank);
		}
	}

	pub fn update_fail(&mut self) {
		self.ticket = FILES_TICKET.next();
		self.bump_revision(self.items.is_empty().not() as u64, FilesCause::Fail);

		self.hidden.clear();
		self.items.clear();
	}

	pub fn update_create(&mut self, files: Files) {
		if files.is_empty() {
			return;
		}

		macro_rules! go {
			($dst:expr, $src:expr, $inc:literal) => {
				let mut todo: HashMap<_, _> = $src.into_iter().map(|f| (f.key().to_owned(), f)).collect();
				for f in &$dst {
					if todo.remove(&f.key()).is_some() && todo.is_empty() {
						break;
					}
				}
				if !todo.is_empty() {
					self.bump_revision($inc, FilesCause::Create);
					$dst.extend(todo.into_values());
				}
			};
		}

		let (hidden, items) = self.split_files(files);
		if !items.is_empty() {
			go!(self.items, items, 1);
		}
		if !hidden.is_empty() {
			go!(self.hidden, hidden, 0);
		}
	}

	pub fn update_delete(&mut self, mut keys: HashSet<PathBufDyn>) -> Vec<usize> {
		keys.retain(|k| !k.is_empty());
		let mut deleted = Vec::with_capacity(keys.len());

		if !keys.is_empty() {
			let mut i = 0;
			self.items.retain(|f| {
				let b = keys.remove(&f.key());
				if b {
					deleted.push(i)
				}
				i += 1;
				!b
			});
		}

		if !keys.is_empty() {
			self.hidden.retain(|f| !keys.remove(&f.key()));
		}

		self.bump_revision(deleted.is_empty().not() as u64, FilesCause::Delete);
		deleted
	}

	pub fn update_existing(
		&mut self,
		mut files: HashMap<PathBufDyn, File>,
	) -> (HashMap<PathBufDyn, File>, HashMap<PathBufDyn, File>) {
		files.retain(|k, f| !k.is_empty() && !f.key().is_empty());
		if files.is_empty() {
			return Default::default();
		}

		macro_rules! go {
			($dst:expr, $src:expr, $inc:literal) => {
				let mut b = true;
				for i in 0..$dst.len() {
					if let Some(f) = $src.remove(&$dst[i].key()) {
						b = b && $dst[i].hits(&f);
						b = b && $dst[i].url == f.url;

						$dst[i] = f;
						if $src.is_empty() {
							break;
						}
					}
				}
				self.bump_revision(if b { 0 } else { $inc }, FilesCause::Update);
			};
		}

		let (mut hidden, mut items) = if let Some(filter) = &self.filter {
			files
				.into_iter()
				.partition(|(_, f)| (f.is_hidden() && !self.show_hidden) || !filter.matches(f.urn()))
		} else if self.show_hidden {
			(HashMap::new(), files)
		} else {
			files.into_iter().partition(|(_, f)| f.is_hidden())
		};

		if !items.is_empty() {
			go!(self.items, items, 1);
		}
		if !hidden.is_empty() {
			go!(self.hidden, hidden, 0);
		}
		(hidden, items)
	}

	pub fn update_upsert(&mut self, mut files: HashMap<PathBufDyn, File>) {
		files.retain(|k, f| !k.is_empty() && !f.key().is_empty());
		if files.is_empty() {
			return;
		}

		let revision = self.revision;
		self.update_delete(
			files.iter().filter(|&(k, f)| k != f.key()).map(|(_, f)| f.key().into()).collect(),
		);

		let (hidden, items) = self.update_existing(files);
		if self.revision != revision {
			self.cause = FilesCause::Upsert;
		}

		self.hidden.extend(hidden.into_values());
		if !items.is_empty() {
			self.bump_revision(1, FilesCause::Upsert);
			self.items.extend(items.into_values());
		}
	}

	pub fn catchup_revision(&mut self) -> bool {
		if self.version == self.revision {
			return false;
		}

		self.version = self.revision;
		self.sorter.sort(&mut self.items, &self.sizes, &self.ranks);
		true
	}

	fn bump_revision(&mut self, delta: u64, cause: FilesCause) {
		if delta != 0 {
			self.revision += delta;
			self.cause = cause;
		}
	}

	fn split_files(&self, files: impl IntoIterator<Item = File>) -> (Files, Files) {
		let files = files.into_iter().filter(|f| !f.key().is_empty());
		if let Some(filter) = &self.filter {
			files.partition(|f| (f.is_hidden() && !self.show_hidden) || !filter.matches(f.urn()))
		} else if self.show_hidden {
			(Files::default(), files.collect())
		} else {
			files.partition(|f| f.is_hidden())
		}
	}
}

impl Entries {
	// --- Items
	#[inline]
	pub fn all(&self) -> impl Iterator<Item = &File> { self.items.iter().chain(&self.hidden) }

	#[inline]
	pub fn position(&self, key: PathDyn) -> Option<usize> {
		if key.is_empty() { None } else { self.iter().position(|f| f.key() == key) }
	}

	// --- Ticket
	#[inline]
	pub fn ticket(&self) -> Id { self.ticket }

	// --- Sorter
	#[inline]
	pub fn sorter(&self) -> &FilesSorter { &self.sorter }

	pub fn set_sorter(&mut self, sorter: FilesSorter) {
		if self.sorter != sorter {
			self.sorter = sorter;
			self.bump_revision(1, FilesCause::Sort);
		}
	}

	// --- Filter
	#[inline]
	pub fn filter(&self) -> Option<&Filter> { self.filter.as_ref() }

	pub fn set_filter(&mut self, filter: Option<Filter>) -> bool {
		if self.filter == filter {
			return false;
		}

		self.filter = filter;
		if self.filter.is_none() {
			let take = mem::take(&mut self.hidden);
			let (hidden, items) = self.split_files(take);

			self.hidden = hidden;
			if !items.is_empty() {
				self.items.extend(items);
				self.sorter.sort(&mut self.items, &self.sizes, &self.ranks);
			}
			return true;
		}

		let it = mem::take(&mut self.items).into_iter().chain(mem::take(&mut self.hidden));
		(self.hidden, self.items) = self.split_files(it);
		self.sorter.sort(&mut self.items, &self.sizes, &self.ranks);
		true
	}

	// --- Show hidden
	pub fn set_show_hidden(&mut self, state: bool) {
		if mem::replace(&mut self.show_hidden, state) == state {
			return;
		}

		let len = self.items.len();
		let take =
			if self.show_hidden { mem::take(&mut self.hidden) } else { mem::take(&mut self.items) };
		if take.is_empty() {
			return;
		}

		let (hidden, items) = self.split_files(take);
		self.hidden.extend(hidden);
		self.items.extend(items);

		let cause = if state { FilesCause::Reveal } else { FilesCause::Conceal };
		self.bump_revision((self.items.len() != len) as u64, cause);
	}
}

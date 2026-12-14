use std::{mem, ops::{Deref, DerefMut}};

use hashbrown::{HashMap, HashSet};
use yazi_shared::{id::Id, path::{PathBufDyn, PathDyn, PathLike}};

use super::{Filter, Visibility};
use crate::{file::File, files::Files, op::{FILES_TICKET, FilesCause}, sorter::{FilesSorter, SortBy}};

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

	sorter:     FilesSorter,
	visibility: Visibility,
}

impl Deref for Entries {
	type Target = Files;

	fn deref(&self) -> &Self::Target { &self.items }
}

impl DerefMut for Entries {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.items }
}

impl Entries {
	pub fn new(hidden: bool) -> Self {
		Self { visibility: Visibility::new(hidden), ..Default::default() }
	}

	pub fn update_full(&mut self, files: Files) {
		self.ticket = FILES_TICKET.next();

		self.hidden = Files::default();
		let items = self.visibility.split(files, &mut self.hidden);

		self.bump_revision(!items.is_empty() || !self.items.is_empty(), FilesCause::Full);
		self.items = items;
	}

	pub fn update_part(&mut self, files: Files, ticket: Id) {
		if files.is_empty() {
			self.ticket = ticket;
			self.bump_revision(!self.items.is_empty(), FilesCause::Part);
			self.hidden.clear();
			self.items.clear();
		} else if ticket == self.ticket {
			let items = self.visibility.split(files, &mut self.hidden);
			self.bump_revision(!items.is_empty(), FilesCause::Part);
			self.items.extend(items);
		}
	}

	pub fn update_size(&mut self, mut sizes: HashMap<PathBufDyn, u64>) {
		let mut changed = false;

		if self.sizes.is_empty() {
			sizes.retain(|key, _| !key.is_empty());
			(changed, self.sizes) = (!sizes.is_empty(), mem::take(&mut sizes));
		} else {
			self.sizes.reserve(sizes.len().div_ceil(2));
		}

		for (key, size) in sizes {
			if !key.is_empty() {
				changed |= self.sizes.insert(key, size) != Some(size);
			}
		}

		self.bump_revision(changed && self.sorter.by == SortBy::Size, FilesCause::Size);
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

		self.bump_revision(changed && self.sorter.by == SortBy::Custom, FilesCause::Rank);
	}

	pub fn update_fail(&mut self) {
		self.ticket = FILES_TICKET.next();
		self.bump_revision(!self.items.is_empty(), FilesCause::Fail);

		self.hidden.clear();
		self.items.clear();
	}

	pub fn update_create(&mut self, files: Files) {
		let len = self.items.len();
		let mut hidden = Files::default();
		let items = self.visibility.split(files, &mut hidden);

		for (src, dst) in [(items, &mut self.items), (hidden, &mut self.hidden)] {
			if src.is_empty() {
				continue;
			}

			let mut todo: HashMap<_, _> = src.into_iter().map(|f| (f.key().to_owned(), f)).collect();
			for f in &*dst {
				if todo.remove(&f.key()).is_some() && todo.is_empty() {
					break;
				}
			}

			dst.extend(todo.into_values());
		}

		self.bump_revision(self.items.len() != len, FilesCause::Create);
	}

	/// Returns the number of visible entries removed before the given index.
	pub fn update_delete(&mut self, mut keys: HashSet<PathBufDyn>, before: usize) -> usize {
		keys.retain(|k| !k.is_empty());

		let (total, mut deleted, mut i) = (keys.len(), 0, 0);
		let remove = |f: &mut File| {
			let found = keys.remove(&f.key());

			deleted += (found && i < before) as usize;
			i += 1;

			found
		};

		self.items.extract_if(.., remove).take(total).for_each(drop);
		let remaining = keys.len();
		self.hidden.extract_if(.., |f| keys.remove(&f.key())).take(remaining).for_each(drop);

		self.bump_revision(remaining != total, FilesCause::Delete);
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

		let update = |src: &mut HashMap<PathBufDyn, File>, dst: &mut [File]| {
			if src.is_empty() {
				return false;
			}

			let mut changed = false;
			for f in dst {
				let Some(new) = src.remove(&f.key()) else { continue };
				changed = changed || !f.hits(&new) || f.url != new.url;

				*f = new;
				if src.is_empty() {
					break;
				}
			}

			changed
		};

		let mut hidden = self.visibility.extract_hidden(&mut files);

		let changed = update(&mut files, &mut self.items);
		update(&mut hidden, &mut self.hidden);

		self.bump_revision(changed, FilesCause::Update);
		(hidden, files)
	}

	pub fn update_upsert(&mut self, files: HashMap<PathBufDyn, File>) {
		let revision = self.revision;
		let renamed = files.iter().filter(|&(k, f)| k != f.key() && !k.is_empty());
		self.update_delete(renamed.map(|(_, f)| f.key().into()).collect(), 0);

		let (hidden, items) = self.update_existing(files);
		if self.revision != revision {
			self.cause = FilesCause::Upsert;
		}

		self.hidden.extend(hidden.into_values());
		self.bump_revision(!items.is_empty(), FilesCause::Upsert);
		self.items.extend(items.into_values());
	}

	pub fn catchup_revision(&mut self) -> bool {
		if self.version == self.revision {
			return false;
		}

		self.version = self.revision;
		self.sorter.sort(&mut self.items, &self.sizes, &self.ranks);
		true
	}

	fn bump_revision(&mut self, changed: bool, cause: FilesCause) -> bool {
		if changed {
			self.revision += 1;
			self.cause = cause;
		}
		changed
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
		let changed = self.sorter.update(sorter);
		self.bump_revision(changed, FilesCause::Sort);
	}

	#[inline]
	pub fn needs_sort(&self) -> bool { self.version != self.revision && !self.items.is_empty() }

	// --- Filter
	#[inline]
	pub fn filter(&self) -> Option<&Filter> { self.visibility.filter.as_ref() }

	/// Returns whether any previously hidden entries became visible.
	pub fn set_filter(&mut self, new: Option<Filter>) -> bool {
		if self.visibility.filter == new {
			return false;
		}

		let recheck = self.visibility.replace_filter(new).map_or(0, |_| self.hidden.len());
		if let Some(filter) = &self.visibility.filter {
			self.hidden.extend(self.items.extract_if(.., |f| !filter.matches(f.urn())));
		}

		let revealed = self.reveal(recheck);
		if self.visibility.filter.is_none() {
			self.hidden.shrink_to_fit(); // Tighten memory usage a bit if the filter is removed.
		}

		revealed
	}

	// --- Show hidden
	pub fn set_hidden(&mut self, show: bool) {
		if self.visibility.replace_hidden(show) == show {
			return;
		}

		if show {
			self.reveal(self.hidden.len());
			return;
		}

		let len = self.items.len();
		self.hidden.extend(self.items.extract_if(.., |f| f.is_hidden()));

		let cause = self.cause.conceal(self.version != self.revision);
		self.bump_revision(self.items.len() != len, cause);
	}

	fn reveal(&mut self, end: usize) -> bool {
		let len = self.items.len();
		if self.visibility.is_unrestricted() {
			self.items.append(&mut self.hidden);
		} else {
			self.items.extend(self.hidden.extract_if(..end, |f| self.visibility.visible(f)));
		}

		self.bump_revision(self.items.len() != len, FilesCause::Reveal)
	}
}

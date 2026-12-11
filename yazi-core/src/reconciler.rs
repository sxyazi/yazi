use std::iter;

use hashbrown::{HashMap, HashSet};
use yazi_fs::{file::File, op::FilesOp};
use yazi_shared::{path::{PathBufDyn, PathDyn}, url::{Url, UrlBuf}};
use yazi_shim::IteratorExt;

use crate::{mgr::{Mgr, Yanked}, tab::{Folder, History, Selected, Tab}};

pub struct Reconciler<'a> {
	current: &'a Folder,
	parent:  &'a Option<Folder>,
	history: &'a History,

	selected: &'a mut Selected,
	yanked:   &'a mut Yanked,
}

impl<'a> Reconciler<'a> {
	pub fn new(tab: usize, mgr: &'a mut Mgr) -> Self {
		let Mgr { tabs, yanked, .. } = mgr;
		let Tab { current, parent, history, selected, .. } = &mut tabs[tab];
		Self { current, parent, history, selected, yanked }
	}

	pub fn apply(&mut self, op: &FilesOp) {
		let cwd = op.cwd();

		match op {
			FilesOp::Full(_, files) => self.scan(cwd, files, true),
			FilesOp::Done(_, ticket) if let Some(f) = self.folder(cwd) => {
				if f.stage.is_loading() && f.entries.ticket() == *ticket {
					self.scan(cwd, f.entries.all(), true);
				}
			}
			FilesOp::Create(_, files) => self.scan(cwd, files, false),
			FilesOp::Delete(_, keys) => self.delete(cwd, keys),
			FilesOp::Update(_, files) | FilesOp::Upsert(_, files) => self.update(cwd, files),
			_ => {}
		}
	}

	fn scan<'f, I>(&mut self, cwd: Url, files: I, authoritative: bool)
	where
		I: IntoIterator<Item = &'f File>,
	{
		let mut tracked: HashMap<_, _> = self
			.selected
			.urls()
			.chain(self.yanked.urls())
			.filter_map(|u| child_key(u, cwd))
			.map(|k| (k, None))
			.collect();

		if tracked.is_empty() {
			return;
		}

		for file in files {
			tracked.get_mut(&file.key()).map(|f| *f = Some(file));
		}

		let selected = Patch::from_scan(self.selected.urls(), cwd, &tracked, authoritative);
		let yanked = Patch::from_scan(self.yanked.urls(), cwd, &tracked, authoritative);
		drop(tracked);

		selected.apply_selected(self.selected);
		yanked.apply_yanked(self.yanked);
	}

	fn delete(&mut self, cwd: Url, keys: &HashSet<PathBufDyn>) {
		let selected = Patch::from_delete(self.selected.urls(), cwd, keys);
		let yanked = Patch::from_delete(self.yanked.urls(), cwd, keys);

		selected.apply_selected(self.selected);
		yanked.apply_yanked(self.yanked);
	}

	fn update(&mut self, cwd: Url, files: &HashMap<PathBufDyn, File>) {
		let selected = Patch::from_update(self.selected.urls(), cwd, files);
		let yanked = Patch::from_update(self.yanked.urls(), cwd, files);

		selected.apply_selected(self.selected);
		yanked.apply_yanked(self.yanked);
	}

	fn folder(&self, cwd: Url) -> Option<&'a Folder> {
		iter::once(self.current)
			.chain(self.parent.as_ref())
			.find(|f| f.url == cwd)
			.or_else(|| self.history.get(cwd))
	}
}

// --- Patch
#[derive(Default)]
struct Patch<'a> {
	removal: Vec<UrlBuf>,
	files:   Vec<&'a File>,
}

impl<'a> Patch<'a> {
	fn from_scan<'u>(
		urls: impl Iterator<Item = Url<'u>>,
		cwd: Url,
		tracked: &HashMap<PathDyn<'u>, Option<&'a File>>,
		authoritative: bool,
	) -> Self {
		let mut me = Self::default();
		for url in urls {
			let Some(key) = child_key(url, cwd) else { continue };
			match tracked.get(&key).copied().flatten() {
				Some(file) if file.url == url => me.files.push(file),
				Some(file) if authoritative => {
					me.removal.push(url.to_owned());
					me.files.push(file);
				}
				None if authoritative => me.removal.push(url.to_owned()),
				_ => {}
			}
		}
		me
	}

	fn from_delete<'u>(
		urls: impl Iterator<Item = Url<'u>>,
		cwd: Url,
		keys: &HashSet<PathBufDyn>,
	) -> Self {
		Self {
			removal: urls
				.filter(|&u| child_key(u, cwd).is_some_and(|k| keys.contains(&k)))
				.owned()
				.collect(),
			files:   vec![],
		}
	}

	fn from_update<'u>(
		urls: impl Iterator<Item = Url<'u>>,
		cwd: Url,
		files: &'a HashMap<PathBufDyn, File>,
	) -> Self {
		let mut me = Self::default();
		for url in urls {
			let Some(key) = child_key(url, cwd) else { continue };
			let Some(file) = files.get(&key).filter(|f| !f.key().is_empty()) else {
				continue;
			};

			if file.url != url {
				me.removal.push(url.to_owned());
			}
			me.files.push(file);
		}
		me
	}

	fn apply_selected(self, selected: &mut Selected) {
		selected.remove_many(&self.removal);
		for file in self.files {
			selected.upsert(file);
		}
	}

	fn apply_yanked(self, yanked: &mut Yanked) {
		yanked.remove_many(&self.removal);
		for file in self.files {
			yanked.upsert(file);
		}
	}
}

#[inline]
fn child_key<'a>(url: Url<'a>, cwd: Url) -> Option<PathDyn<'a>> {
	let (trail, key) = url.pair()?;
	(trail == cwd).then_some(key)
}

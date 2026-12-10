use std::ops::{Deref, DerefMut};

use anyhow::Result;
use yazi_core::Ctx;
use yazi_fs::{FolderStage, file::File};
use yazi_macro::render;
use yazi_shared::{id::Id, path::PathDyn, url::UrlBuf};

use crate::act;

pub(crate) struct Checkpoint<'a, 'core> {
	cx: &'a mut Ctx<'core>,

	tab:              Id,
	tabs:             usize,
	cwd:              UrlBuf,
	parent_stage:     Option<FolderStage>,
	parent_revision:  Option<u64>,
	parent_version:   Option<u64>,
	current_stage:    FolderStage,
	current_revision: u64,
	current_version:  u64,
	current_len:      usize,
	preview_stage:    Option<FolderStage>,
	preview_revision: u64,
	hovered:          Option<File>,
}

impl<'core> Deref for Checkpoint<'_, 'core> {
	type Target = Ctx<'core>;

	fn deref(&self) -> &Self::Target { self.cx }
}

impl DerefMut for Checkpoint<'_, '_> {
	fn deref_mut(&mut self) -> &mut Self::Target { self.cx }
}

impl Drop for Checkpoint<'_, '_> {
	fn drop(&mut self) { self.refresh().ok(); }
}

impl<'a, 'core> Checkpoint<'a, 'core> {
	pub(super) fn new(cx: &'a mut Ctx<'core>) -> Self {
		let parent = cx.parent();
		let current = cx.current();
		let preview = cx.hovered_folder();

		Self {
			tab: cx.active().id,
			tabs: cx.tabs().len(),
			cwd: cx.cwd().to_owned(),
			parent_stage: parent.map(|f| f.stage.clone()),
			parent_revision: parent.map(|f| f.entries.revision),
			parent_version: parent.map(|f| f.entries.version),
			current_stage: current.stage.clone(),
			current_revision: current.entries.revision,
			current_version: current.entries.version,
			current_len: current.entries.len(),
			preview_stage: preview.map(|f| f.stage.clone()),
			preview_revision: preview.map_or(0, |f| f.entries.revision),
			hovered: cx.hovered().cloned(),

			cx,
		}
	}

	pub(super) fn saved_hovered_key(&self) -> Option<PathDyn<'_>> {
		self.hovered.as_ref().map(File::key)
	}

	fn tabs_changed(&self) -> bool {
		self.tab != self.cx.active().id || self.tabs != self.cx.tabs().len()
	}

	fn cwd_changed(&self) -> bool { self.cx.cwd() != self.cwd }

	fn parent_changed(&self) -> bool {
		let parent = self.parent();
		self.parent_stage.as_ref() != parent.map(|f| &f.stage)
			|| self.parent_revision != parent.map(|f| f.entries.revision)
	}

	fn current_changed(&self) -> bool {
		let current = self.current();
		self.current_stage != current.stage || self.current_revision != current.entries.revision
	}

	fn preview_changed(&self) -> bool {
		let preview = self.cx.hovered_folder();
		self.preview_stage.as_ref() != preview.map(|f| &f.stage)
			|| self.preview_revision != preview.map_or(0, |f| f.entries.revision)
	}

	fn hovered_url_changed(&self) -> bool { self.hovered.as_ref() != self.cx.hovered() }

	fn hovered_stat_changed(&self) -> bool {
		self.hovered.as_ref().zip(self.cx.hovered()).is_some_and(|(a, b)| !a.hits(b))
	}

	fn version_changed(&self) -> bool {
		self.current_version != self.cx.current().entries.version
			|| self.parent_version != self.cx.parent().map(|f| f.entries.version)
	}

	fn prework_changed(&self) -> bool {
		let entries = &self.current().entries;
		self.current_len < entries.len()
			|| (self.current_revision != entries.revision && entries.cause.affects_prework())
	}

	pub(super) fn loading_changed(&self) -> bool {
		(self.current_changed() && self.current().stage.is_loading())
			|| (self.parent_changed() && self.parent().is_some_and(|f| f.stage.is_loading()))
	}

	fn watched_dirs_changed(&self) -> bool {
		self.hovered.as_ref().filter(|f| f.is_dir()) != self.cx.hovered().filter(|f| f.is_dir())
	}

	fn refresh(&mut self) -> Result<()> {
		if self.tabs_changed() { self.refresh_full() } else { self.refresh_incremental() }
	}

	fn refresh_full(&mut self) -> Result<()> {
		let cx = &mut Ctx::renew(self.cx);

		act!(mgr:sync, cx)?;
		act!(mgr:peek, cx, true)?;
		act!(mgr:watch, cx).ok();
		act!(mgr:update_paged, cx)?;
		cx.tasks.prework_sorted(&cx.current().entries);

		Ok(())
	}

	fn refresh_incremental(&mut self) -> Result<()> {
		let navigated = self.cwd_changed();
		let moved = self.hovered_url_changed();
		let force = !moved && self.preview_changed();
		let watch = navigated || self.watched_dirs_changed();
		let peek = navigated || moved || force || self.hovered_stat_changed();
		let revised = self.current_changed();
		let paged = revised || navigated || self.version_changed();
		let prework = navigated || self.prework_changed();

		if peek {
			act!(mgr:peek, self.cx, force)?;
		}
		if watch {
			act!(mgr:watch, self.cx).ok();
		}
		if paged {
			act!(mgr:update_paged, self.cx)?;
		}
		if prework {
			self.cx.tasks.prework_sorted(&self.cx.current().entries);
		}

		render!(revised || self.parent_changed());
		Ok(())
	}
}

use std::borrow::Cow;

use yazi_config::plugin::{FetcherArc, PreloaderArc};
use yazi_shared::{id::Id, url::{UrlBuf, UrlLike}};

use crate::{Task, TaskIn, TaskProg, file::{FileInCopy, FileInMove}};

#[derive(Debug)]
pub(crate) enum HookIn {
	Copy(HookInOutCopy),
	Move(HookInOutMove),
	Delete(HookInDelete),
	Trash(HookInTrash),
	Link(HookInOutLink),
	Hardlink(HookInOutHardlink),
	Download(HookInDownload),
	Upload(HookInUpload),
	Fetch(HookInFetch),
	Preload(HookInPreload),
}

impl_from_in!(
	Copy(HookInOutCopy),
	Move(HookInOutMove),
	Delete(HookInDelete),
	Trash(HookInTrash),
	Link(HookInOutLink),
	Hardlink(HookInOutHardlink),
	Download(HookInDownload),
	Upload(HookInUpload),
	Fetch(HookInFetch),
	Preload(HookInPreload),
);

impl TaskIn for HookIn {
	type Prog = ();

	fn id(&self) -> Id {
		match self {
			Self::Copy(r#in) => r#in.id(),
			Self::Move(r#in) => r#in.id(),
			Self::Delete(r#in) => r#in.id(),
			Self::Trash(r#in) => r#in.id(),
			Self::Link(r#in) => r#in.id(),
			Self::Hardlink(r#in) => r#in.id(),
			Self::Download(r#in) => r#in.id(),
			Self::Upload(r#in) => r#in.id(),
			Self::Fetch(r#in) => r#in.id(),
			Self::Preload(r#in) => r#in.id(),
		}
	}

	fn set_id(&mut self, id: Id) -> &mut Self {
		match self {
			Self::Copy(r#in) => r#in.id = id,
			Self::Move(r#in) => r#in.id = id,
			Self::Delete(r#in) => r#in.id = id,
			Self::Trash(r#in) => r#in.id = id,
			Self::Link(r#in) => r#in.id = id,
			Self::Hardlink(r#in) => r#in.id = id,
			Self::Download(r#in) => r#in.id = id,
			Self::Upload(r#in) => r#in.id = id,
			Self::Fetch(r#in) => r#in.id = id,
			Self::Preload(r#in) => r#in.id = id,
		}
		self
	}

	fn title(&self) -> Cow<'_, str> {
		match self {
			Self::Copy(r#in) => r#in.title(),
			Self::Move(r#in) => r#in.title(),
			Self::Delete(r#in) => r#in.title(),
			Self::Trash(r#in) => r#in.title(),
			Self::Link(r#in) => r#in.title(),
			Self::Hardlink(r#in) => r#in.title(),
			Self::Download(r#in) => r#in.title(),
			Self::Upload(r#in) => r#in.title(),
			Self::Fetch(r#in) => r#in.title(),
			Self::Preload(r#in) => r#in.title(),
		}
	}
}

// --- Copy
#[derive(Debug)]
pub(crate) struct HookInOutCopy {
	pub(crate) id:   Id,
	pub(crate) from: UrlBuf,
	pub(crate) to:   UrlBuf,
}

impl From<&FileInCopy> for HookInOutCopy {
	fn from(value: &FileInCopy) -> Self {
		Self { id: Id::ZERO, from: value.from.clone(), to: value.to.clone() }
	}
}

impl TaskIn for HookInOutCopy {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> {
		format!("Hook: copy {} to {}", self.from.display(), self.to.display()).into()
	}
}

impl HookInOutCopy {
	pub(crate) fn reduce(self, task: &mut Task) {
		if let TaskProg::FileCopy(_) = &task.prog {
			task.with_hook(self);
		}
	}
}

// --- Move
#[derive(Debug)]
pub(crate) struct HookInOutMove {
	pub(crate) id:    Id,
	pub(crate) from:  UrlBuf,
	pub(crate) to:    UrlBuf,
	pub(crate) clean: bool,
}

impl TaskIn for HookInOutMove {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> {
		format!("Hook: move {} to {}", self.from.display(), self.to.display()).into()
	}
}

impl From<&FileInMove> for HookInOutMove {
	fn from(value: &FileInMove) -> Self {
		Self { id: Id::ZERO, from: value.from.clone(), to: value.to.clone(), clean: false }
	}
}

impl HookInOutMove {
	pub(crate) fn with_clean(self) -> Self { Self { clean: true, ..self } }

	pub(crate) fn reduce(self, task: &mut Task) {
		if let TaskProg::FileMove(_) = &task.prog {
			task.with_hook(self);
		}
	}
}

// --- Delete
#[derive(Debug)]
pub(crate) struct HookInDelete {
	pub(crate) id:     Id,
	pub(crate) target: UrlBuf,
}

impl TaskIn for HookInDelete {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: delete {}", self.target.display()).into() }
}

impl HookInDelete {
	pub(crate) fn new(target: impl Into<UrlBuf>) -> Self {
		Self { id: Id::ZERO, target: target.into() }
	}
}

// --- Trash
#[derive(Debug)]
pub(crate) struct HookInTrash {
	pub(crate) id:     Id,
	pub(crate) target: UrlBuf,
}

impl TaskIn for HookInTrash {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: trash {}", self.target.display()).into() }
}

impl HookInTrash {
	pub(crate) fn new(target: impl Into<UrlBuf>) -> Self {
		Self { id: Id::ZERO, target: target.into() }
	}
}

// --- Link
#[derive(Debug)]
pub(crate) struct HookInOutLink {
	pub(crate) id: Id,
	pub(crate) to: UrlBuf,
}

impl TaskIn for HookInOutLink {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: link to {}", self.to.display()).into() }
}

impl HookInOutLink {
	pub(crate) fn new(to: impl Into<UrlBuf>) -> Self { Self { id: Id::ZERO, to: to.into() } }

	pub(crate) fn reduce(self, task: &mut Task) {
		if let TaskProg::FileLink(_) = &task.prog {
			task.with_hook(self);
		}
	}
}

// --- Hardlink
#[derive(Debug)]
pub(crate) struct HookInOutHardlink {
	pub(crate) id: Id,
	pub(crate) to: UrlBuf,
}

impl TaskIn for HookInOutHardlink {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: hardlink to {}", self.to.display()).into() }
}

impl HookInOutHardlink {
	pub(crate) fn new(to: impl Into<UrlBuf>) -> Self { Self { id: Id::ZERO, to: to.into() } }

	pub(crate) fn reduce(self, task: &mut Task) {
		if let TaskProg::FileHardlink(_) = &task.prog {
			task.with_hook(self);
		}
	}
}

// --- Download
#[derive(Debug)]
pub(crate) struct HookInDownload {
	pub(crate) id:     Id,
	pub(crate) target: UrlBuf,
}

impl TaskIn for HookInDownload {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: download {}", self.target.display()).into() }
}

impl HookInDownload {
	pub(crate) fn new(target: impl Into<UrlBuf>) -> Self {
		Self { id: Id::ZERO, target: target.into() }
	}
}

// --- Upload
#[derive(Debug)]
pub(crate) struct HookInUpload {
	pub(crate) id:     Id,
	pub(crate) target: UrlBuf,
}

impl TaskIn for HookInUpload {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: upload {}", self.target.display()).into() }
}

impl HookInUpload {
	pub(crate) fn new(target: impl Into<UrlBuf>) -> Self {
		Self { id: Id::ZERO, target: target.into() }
	}
}

// --- Fetch
#[derive(Debug)]
pub(crate) struct HookInFetch {
	pub(crate) id:     Id,
	pub(crate) idx:    u8,
	pub(crate) rev:    u16,
	pub(crate) hashes: Vec<u64>,
}

impl TaskIn for HookInFetch {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: run {}-th fetcher", self.idx).into() }
}

impl HookInFetch {
	pub(crate) fn new(fetcher: &FetcherArc, hashes: Vec<u64>) -> Self {
		Self { id: Id::ZERO, idx: fetcher.idx, rev: fetcher.rev, hashes }
	}
}

// --- Preload
#[derive(Debug)]
pub(crate) struct HookInPreload {
	pub(crate) id:   Id,
	pub(crate) idx:  u8,
	pub(crate) rev:  u16,
	pub(crate) hash: u64,
}

impl TaskIn for HookInPreload {
	type Prog = ();

	fn id(&self) -> Id { self.id }

	fn set_id(&mut self, id: Id) -> &mut Self {
		self.id = id;
		self
	}

	fn title(&self) -> Cow<'_, str> { format!("Hook: run {}-th preloader", self.idx).into() }
}

impl HookInPreload {
	pub(crate) fn new(preloader: &PreloaderArc, hash: u64) -> Self {
		Self { id: Id::ZERO, idx: preloader.idx, rev: preloader.rev, hash }
	}
}

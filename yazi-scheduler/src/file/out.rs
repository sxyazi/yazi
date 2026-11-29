use std::io;

use anyhow::{Error, Result};
use yazi_fs::stat::Stat;
use yazi_shared::url::UrlBuf;

use crate::{CleanupState, Task, TaskProg, hook::HookIn};

// --- Copy
#[derive(Debug)]
pub(crate) enum FileOutCopy {
	New(bool, u64),
	Done(bool, Result<u64>),
	Deform(Stat, Error),
	Collected(Result<()>),
	Clean,
}

impl From<Error> for FileOutCopy {
	fn from(value: Error) -> Self { Self::Collected(Err(value)) }
}

impl From<io::Error> for FileOutCopy {
	fn from(value: io::Error) -> Self { Self::Collected(Err(value.into())) }
}

impl FileOutCopy {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileCopy(prog) = &mut task.prog else { return };
		match self {
			Self::New(_is_dir, bytes) => {
				prog.total_files += 1;
				prog.total_bytes += bytes;
			}
			Self::Done(_is_dir, Ok(bytes)) => {
				prog.processed_bytes += bytes;
				prog.succeeded_files += 1;
			}
			Self::Done(_is_dir, Err(reason)) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Deform(stat, reason) => {
				prog.total_files += 1;
				prog.total_bytes += stat.len;
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Collected(Ok(())) => {
				prog.collected = Some(true);
			}
			Self::Collected(Err(reason)) => {
				prog.collected = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- CopyDo
#[derive(Debug)]
pub(crate) enum FileOutCopyDo {
	Adv(u64),
	Succ,
	Fail(Error),
}

impl From<Error> for FileOutCopyDo {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutCopyDo {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileCopy(prog) = &mut task.prog else { return };
		match self {
			Self::Adv(bytes) => {
				prog.processed_bytes += bytes;
			}
			Self::Succ => {
				prog.succeeded_files += 1;
			}
			Self::Fail(reason) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
		}
	}
}

// --- Move
#[derive(Debug)]
pub(crate) enum FileOutMove {
	New(bool, u64),
	Done(bool, Result<u64>),
	Deform(Stat, Error),
	Collected(Result<()>),
	Clean(io::Result<()>),
}

impl From<Error> for FileOutMove {
	fn from(value: Error) -> Self { Self::Collected(Err(value)) }
}

impl From<io::Error> for FileOutMove {
	fn from(value: io::Error) -> Self { Self::Collected(Err(value.into())) }
}

impl FileOutMove {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileMove(prog) = &mut task.prog else { return };
		match self {
			Self::New(_is_dir, bytes) => {
				prog.total_files += 1;
				prog.total_bytes += bytes;
			}
			Self::Done(_is_dir, Ok(bytes)) => {
				prog.processed_bytes += bytes;
				prog.succeeded_files += 1;
			}
			Self::Done(_is_dir, Err(reason)) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Deform(stat, reason) => {
				prog.total_files += 1;
				prog.total_bytes += stat.len;
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Collected(Ok(())) => {
				prog.collected = Some(true);
			}
			Self::Collected(Err(reason)) => {
				prog.collected = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean(Ok(())) => {
				prog.cleaned = CleanupState::Success;
			}
			Self::Clean(Err(reason)) => {
				prog.cleaned = CleanupState::Failed;
				task.log(format!("Failed cleaning up moved file: {reason:?}"));
			}
		}
	}
}

// --- MoveDo
#[derive(Debug)]
pub(crate) enum FileOutMoveDo {
	Adv(u64),
	Succ(bool),
	Fail(Error),
}

impl From<Error> for FileOutMoveDo {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutMoveDo {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileMove(prog) = &mut task.prog else { return };
		match self {
			Self::Adv(bytes) => {
				prog.processed_bytes += bytes;
			}
			Self::Succ(_is_dir) => {
				prog.succeeded_files += 1;
			}
			Self::Fail(reason) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
		}
	}
}

// --- Link
#[derive(Debug)]
pub(crate) enum FileOutLink {
	Succ(u64),
	Fail(Error),
	Clean,
}

impl From<Error> for FileOutLink {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutLink {
	pub(crate) fn reduce(self, task: &mut Task) {
		if let TaskProg::FileLink(prog) = &mut task.prog {
			match self {
				Self::Succ(_) => {
					prog.state = Some(true);
				}
				Self::Fail(reason) => {
					prog.state = Some(false);
					task.log(format!("{reason:?}"));
				}
				Self::Clean => {
					prog.cleaned = CleanupState::Success;
				}
			}
		} else if let TaskProg::FileCopy(prog) = &mut task.prog {
			match self {
				Self::Succ(bytes) => {
					prog.succeeded_files += 1;
					prog.processed_bytes += bytes;
				}
				Self::Fail(reason) => {
					prog.failed_files += 1;
					task.log(format!("{reason:?}"));
				}
				Self::Clean => {}
			}
		}
	}
}

// --- Hardlink
#[derive(Debug)]
pub(crate) enum FileOutHardlink {
	New(bool, u64),
	Deform(Stat, Error),
	Collected(Result<()>),
	Clean,
}

impl From<Error> for FileOutHardlink {
	fn from(value: Error) -> Self { Self::Collected(Err(value)) }
}

impl From<io::Error> for FileOutHardlink {
	fn from(value: io::Error) -> Self { Self::Collected(Err(value.into())) }
}

impl FileOutHardlink {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileHardlink(prog) = &mut task.prog else { return };
		match self {
			Self::New(_is_dir, _bytes) => {
				prog.total += 1;
			}
			Self::Deform(_stat, reason) => {
				prog.total += 1;
				prog.failed += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Collected(Ok(())) => {
				prog.collected = Some(true);
			}
			Self::Collected(Err(reason)) => {
				prog.collected = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- HardlinkDo
#[derive(Debug)]
pub(crate) enum FileOutHardlinkDo {
	Succ,
	Fail(Error),
}

impl From<Error> for FileOutHardlinkDo {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutHardlinkDo {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileHardlink(prog) = &mut task.prog else { return };
		match self {
			Self::Succ => {
				prog.succeeded += 1;
			}
			Self::Fail(reason) => {
				prog.failed += 1;
				task.log(format!("{reason:?}"));
			}
		}
	}
}

// --- Delete
#[derive(Debug)]
pub(crate) enum FileOutDelete {
	Adv(yazi_fs::remover::Delta),
	Succ,
	Fail(Error),
	Clean,
}

impl From<Error> for FileOutDelete {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutDelete {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileDelete(prog) = &mut task.prog else { return };
		match self {
			Self::Adv(delta) => match prog.delta.try_add(delta) {
				Ok(new) => prog.delta = new,
				Err(e) => {
					prog.state = Some(false);
					task.log(e.to_string());
				}
			},
			Self::Succ => {
				prog.state.get_or_insert(true);
			}
			Self::Fail(reason) => {
				prog.state = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- Trash
#[derive(Debug)]
pub(crate) enum FileOutTrash {
	Succ,
	Fail(Error),
	Clean,
}

impl From<Error> for FileOutTrash {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutTrash {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileTrash(prog) = &mut task.prog else { return };
		match self {
			Self::Succ => {
				prog.state = Some(true);
			}
			Self::Fail(reason) => {
				prog.state = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- Download
#[derive(Debug)]
pub(crate) enum FileOutDownload {
	New(bool, u64),
	Deform(Stat, Error),
	Collected(Result<()>),
	Clean,
}

impl From<Error> for FileOutDownload {
	fn from(value: Error) -> Self { Self::Collected(Err(value)) }
}

impl FileOutDownload {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileDownload(prog) = &mut task.prog else { return };
		match self {
			Self::New(_is_dir, bytes) => {
				prog.total_files += 1;
				prog.total_bytes += bytes;
			}
			Self::Deform(stat, reason) => {
				prog.total_files += 1;
				prog.total_bytes += stat.len;
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Collected(Ok(())) => {
				prog.collected = Some(true);
			}
			Self::Collected(Err(reason)) => {
				prog.collected = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- DownloadDo
#[derive(Debug)]
pub(crate) enum FileOutDownloadDo {
	Adv(u64),
	Succ,
	Fail(Error),
}

impl From<Error> for FileOutDownloadDo {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutDownloadDo {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileDownload(prog) = &mut task.prog else { return };
		match self {
			Self::Adv(bytes) => {
				prog.processed_bytes += bytes;
			}
			Self::Succ => {
				prog.succeeded_files += 1;
			}
			Self::Fail(reason) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
		}
	}
}

// --- Upload
#[derive(Debug)]
pub(crate) enum FileOutUpload {
	New(bool, u64),
	Deform(Stat, Error),
	Collected(Result<()>),
	Clean,
}

impl From<Error> for FileOutUpload {
	fn from(value: Error) -> Self { Self::Collected(Err(value)) }
}

impl FileOutUpload {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileUpload(prog) = &mut task.prog else { return };
		match self {
			Self::New(_is_dir, bytes) => {
				prog.total_files += 1;
				prog.total_bytes += bytes;
			}
			Self::Deform(stat, reason) => {
				prog.total_files += 1;
				prog.total_bytes += stat.len;
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
			Self::Collected(Ok(())) => {
				prog.collected = Some(true);
			}
			Self::Collected(Err(reason)) => {
				prog.collected = Some(false);
				task.log(format!("{reason:?}"));
			}
			Self::Clean => {
				prog.cleaned = CleanupState::Success;
			}
		}
	}
}

// --- UploadDo
#[derive(Debug)]
pub(crate) enum FileOutUploadDo {
	Adv(u64),
	Succ(Option<UrlBuf>),
	Fail(Error),
}

impl From<Error> for FileOutUploadDo {
	fn from(value: Error) -> Self { Self::Fail(value) }
}

impl FileOutUploadDo {
	pub(crate) fn reduce(self, task: &mut Task) {
		let TaskProg::FileUpload(prog) = &mut task.prog else { return };
		match self {
			Self::Adv(bytes) => {
				prog.processed_bytes += bytes;
			}
			Self::Succ(target) => {
				if let (Some(target), Some(HookIn::Upload(hook))) = (target, &mut task.hook) {
					hook.target = target;
				}
				prog.succeeded_files += 1;
			}
			Self::Fail(reason) => {
				prog.failed_files += 1;
				task.log(format!("{reason:?}"));
			}
		}
	}
}

use std::mem;

use anyhow::{Result, anyhow};
use tokio::{io::{self, ErrorKind::NotFound}, sync::mpsc};
use yazi_dds::Pump;
use yazi_fs::{Cwd, FsUrl, engine::{Engine, local::Local}, ok_or_not_found, stat::Stat};
use yazi_macro::{ok_or_not_found, warn};
use yazi_shared::url::{AsUrl, UrlBuf};
use yazi_shim::io::ErrorExt;
use yazi_vfs::{Stamp, VfsStat, engine::{self, Successor}, unique_file_with};

use super::{FileInCopy, FileInDelete, FileInHardlink, FileInLink, FileInTrash};
use crate::{LOW, NORMAL, TaskOp, TaskOps, TasksProxy, ctx, ctx_or_not_found, file::{FileIn, FileInDownload, FileInMove, FileInUpload, FileOutCopy, FileOutCopyDo, FileOutDelete, FileOutDownload, FileOutDownloadDo, FileOutHardlink, FileOutHardlinkDo, FileOutLink, FileOutMove, FileOutMoveDo, FileOutTrash, FileOutUpload, FileOutUploadDo, Traverse}, hook::{HookInOutCopy, HookInOutHardlink, HookInOutLink, HookInOutMove}};

pub(crate) struct File {
	ops: TaskOps,
	tx:  async_priority_channel::Sender<FileIn, u8>,
}

impl File {
	pub(crate) fn new(
		ops: &mpsc::UnboundedSender<TaskOp>,
		tx: async_priority_channel::Sender<FileIn, u8>,
	) -> Self {
		Self { ops: ops.into(), tx }
	}

	pub(crate) async fn copy(&self, mut task: FileInCopy) -> Result<(), FileOutCopy> {
		let id = task.id;
		let ops = self.ops.clone();

		if task.force
			&& ctx_or_not_found!(task, engine::same_entry(&task.from, &task.to).await).is_same()
		{
			ops.out(id, HookInOutCopy::from(&task));
			return Ok(ops.out(id, FileOutCopy::Collected(Ok(()))));
		}

		ctx_or_not_found!(task, task.prepare(task.force).await, {
			ops.out(id, HookInOutCopy::from(&task));
			return Ok(ops.out(id, FileOutCopy::Collected(Ok(()))));
		});

		ops.out(id, HookInOutCopy::from(&task));
		TasksProxy::update_succeed(id, [&task.to], true);

		super::traverse::<FileOutCopy, _, _>(
			task,
			async move |task, dir, stat| {
				ops.out(id, FileOutCopy::New(true, stat.len));
				task.create_dir(dir).await?;
				ops.out(id, FileOutCopy::Done(true, Ok(stat.len)));
				Ok(())
			},
			async |task, stat| {
				self.ops.out(id, FileOutCopy::New(false, stat.len));
				if task.preserves_link(stat) {
					self.requeue(task.into_link(), NORMAL);
				} else {
					self.requeue(task, LOW);
				}
				Ok(())
			},
			|stat, err| self.ops.out(id, FileOutCopy::Deform(stat, err)),
			|is_dir, _, err| self.ops.out(id, FileOutCopy::Done(is_dir, Err(err))),
		)
		.await?;

		Ok(self.ops.out(id, FileOutCopy::Collected(Ok(()))))
	}

	pub(crate) async fn copy_do(&self, task: FileInCopy) -> Result<(), FileOutCopyDo> {
		let stat = task.stat.unwrap();

		let rx = ctx!(task, engine::copy(&task.from, &task.to, stat, true).await)?;
		match rx.total_with(|n| self.ops.out(task.id, FileOutCopyDo::Adv(n))).await {
			Err(e) if e.kind() == NotFound => warn!("Copy task partially done: {task:?}"),
			r => _ = ctx!(task, r)?,
		}

		Ok(self.ops.out(task.id, FileOutCopyDo::Succ))
	}

	pub(crate) async fn r#move(&self, mut task: FileInMove) -> Result<(), FileOutMove> {
		let id = task.id;
		let ops = self.ops.clone();

		if !ctx!(task, task.prepare().await)? {
			ops.out(id, HookInOutMove::from(&task));
			return Ok(ops.out(id, FileOutMove::Collected(Ok(()))));
		} else if ctx!(task, self.move_fast(&task).await)? {
			return Ok(ops.out(id, FileOutMove::Collected(Ok(()))));
		}

		let (mut links, mut files) = (vec![], vec![]);
		let reorder = task.follow && ctx!(task, engine::capabilities(&task.from).await)?.has_symlink();

		super::traverse::<FileOutMove, _, _>(
			task,
			async move |task, dir, stat| {
				ops.out(id, FileOutMove::New(true, stat.len));
				task.create_dir(dir).await?;
				ops.out(id, FileOutMove::Done(true, Ok(stat.len)));
				Ok(())
			},
			|task, stat| {
				if task.preserves_link(stat) {
					self.ops.out(id, FileOutMove::New(false, stat.len));
					self.requeue(task, NORMAL);
				} else if !reorder {
					self.ops.out(id, FileOutMove::New(false, stat.len));
					self.requeue(task, LOW);
				} else if stat.is_link() {
					links.push(task);
				} else {
					files.push(task);
				}

				async { Ok(()) }
			},
			|stat, err| self.ops.out(id, FileOutMove::Deform(stat, err)),
			|is_dir, _, err| self.ops.out(id, FileOutMove::Done(is_dir, Err(err))),
		)
		.await?;

		if !links.is_empty() {
			let (tx, mut rx) = mpsc::channel(1);
			for task in links {
				self.ops.out(id, FileOutMove::New(false, task.stat.unwrap().len));
				self.requeue(task.with_drop(&tx), LOW);
			}
			drop(tx);
			_ = rx.recv().await;
		}

		for task in files {
			self.ops.out(id, FileOutMove::New(false, task.stat.unwrap().len));
			self.requeue(task, LOW);
		}

		Ok(self.ops.out(id, FileOutMove::Collected(Ok(()))))
	}

	pub(crate) async fn move_do(&self, task: FileInMove) -> Result<(), FileOutMoveDo> {
		let stat = task.stat.unwrap();

		let rx = ctx!(task, engine::r#move(&task.from, &task.to, stat, task.follow).await)?;
		ctx_or_not_found!(task, rx.total_with(|n| self.ops.out(task.id, FileOutMoveDo::Adv(n))).await);

		Ok(self.ops.out(task.id, FileOutMoveDo::Succ(false)))
	}

	async fn move_fast(&self, task: &FileInMove) -> Result<bool> {
		let id = task.id;
		let stat = task.stat.unwrap();
		let traverse = task.traversable(stat);

		TasksProxy::update_succeed(id, [&task.to], true);
		if task.follow && traverse {
			self.ops.out(id, HookInOutMove::from(task).with_clean());
			return Ok(false); // Traverse to follow links inside the directory anyway.
		}

		let mut first = true;
		let mut advance = |n| {
			if mem::take(&mut first) {
				self.ops.out(id, FileOutMove::New(traverse, stat.len));
			}
			if n > 0 {
				self.ops.out(id, FileOutMoveDo::Adv(n));
			}
		};

		let result = match engine::r#move(&task.from, &task.to, stat, task.follow).await {
			Ok(rx) => ok_or_not_found(rx.total_with(&mut advance).await),
			Err(e) => Err(e),
		};

		match result {
			Ok(_) => {
				advance(0);
				self.ops.out(id, FileOutMove::Done(traverse, Ok(0)));
				self.ops.out(id, HookInOutMove::from(task));
				Ok(true)
			}
			Err(e) if traverse && e.is_dir_conflict() => {
				self.ops.out(id, HookInOutMove::from(task).with_clean());
				Ok(false) // Fall back to traversal for directory conflicts.
			}
			Err(e) => {
				advance(0);
				self.ops.out(id, FileOutMove::Done(traverse, Err(anyhow!("{e}"))));
				Err(e.into())
			}
		}
	}

	pub(crate) async fn link(&self, mut task: FileInLink) -> Result<(), FileOutLink> {
		if task.force
			&& ctx_or_not_found!(task, engine::same_entry(&task.from, &task.to).await).is_same()
		{
			self.ops.out(task.id, HookInOutLink::new(&task.to));
			return Ok(self.ops.out(task.id, FileOutLink::Succ(0)));
		}

		let file = ctx!(task, engine::file(&task.from).await)?;
		let target = ctx!(task, task.target(&file).await)?.into_owned();
		let create = async move |u: &UrlBuf| {
			if file.is_dir_like() {
				engine::symlink_dir(u, &target, task.force).await
			} else {
				engine::symlink_file(u, &target, task.force).await
			}?;

			Pump::push_symlink(u, target.clone());
			Ok(())
		};

		if task.force {
			ctx!(task, create(&task.to).await)?;
		} else {
			(task.to, ()) = ctx!(
				task,
				unique_file_with(task.to.clone(), create).await,
				"Cannot determine unique destination name"
			)?;
		}

		self.ops.out(task.id, HookInOutLink::new(task.to));
		Ok(self.ops.out(task.id, FileOutLink::Succ(0)))
	}

	pub(crate) async fn link_do(&self, task: FileInLink) -> Result<(), FileOutLink> {
		let stat = task.stat.unwrap();
		if ctx_or_not_found!(task, engine::same_entry(&task.from, &task.to).await).is_same() {
			return Ok(self.ops.out(task.id, FileOutLink::Succ(stat.len)));
		}

		let file = ctx!(task, engine::file(&task.from).await)?;
		let target = ctx!(task, task.target(&file).await)?;

		ctx!(
			task,
			if file.is_dir_like() {
				engine::symlink_dir(&task.to, target, true).await
			} else {
				engine::symlink_file(&task.to, target, true).await
			}
		)?;

		Ok(self.ops.out(task.id, FileOutLink::Succ(stat.len)))
	}

	pub(crate) async fn hardlink(&self, mut task: FileInHardlink) -> Result<(), FileOutHardlink> {
		let id = task.id;
		let stat = ctx!(task, task.init().await)?;
		let traverse = task.traversable(stat);

		ctx!(task, task.prepare_dir().await)?;
		if traverse || task.force {
			self.ops.out(id, HookInOutHardlink::new(&task.to));
		}

		if traverse
			&& task.force
			&& ctx_or_not_found!(task, engine::same_file(&task.from, &task.to).await).is_same()
		{
			return Ok(self.ops.out(id, FileOutHardlink::Collected(Ok(()))));
		}

		super::traverse::<FileOutHardlink, _, _>(
			task,
			async |task, dir, _| {
				if !task.force && dir == task.to {
					return Ok(()); // Non-forced directory is already created by `prepare()`.
				}

				task.create_dir(dir).await?;
				Ok(())
			},
			async |task, stat| {
				self.ops.out(id, FileOutHardlink::New(false, stat.len));
				Ok(self.requeue(task, NORMAL))
			},
			|stat, err| self.ops.out(id, FileOutHardlink::Deform(stat, err)),
			|_, stat, err| self.ops.out(id, FileOutHardlink::Deform(stat, err)),
		)
		.await?;

		Ok(self.ops.out(id, FileOutHardlink::Collected(Ok(()))))
	}

	pub(crate) async fn hardlink_do(
		&self,
		mut task: FileInHardlink,
	) -> Result<(), FileOutHardlinkDo> {
		let from = task.from.clone();
		let create = async move |u: &UrlBuf| engine::hardlink(&from, u, task.follow, task.force).await;

		if task.top && !task.force {
			(task.to, ()) = ctx!(
				task,
				unique_file_with(task.to.clone(), create).await,
				"Cannot determine unique destination name"
			)?;
			self.ops.out(task.id, HookInOutHardlink::new(&task.to));
		} else {
			ctx!(task, create(&task.to).await)?;
		}

		Pump::push_hardlink(task.from, task.to);
		Ok(self.ops.out(task.id, FileOutHardlinkDo::Succ))
	}

	pub(crate) async fn delete(&self, task: FileInDelete) -> Result<(), FileOutDelete> {
		let result: io::Result<()> = async {
			let stat = ok_or_not_found!(engine::lstat(&task.target).await, return Ok(()));
			if stat.is_dir() && !stat.is_indirect() {
				engine::remove_dir_all(&task.target)
					.await?
					.total_with(|n| self.ops.out(task.id, FileOutDelete::Adv(n)))
					.await?;
			} else if stat.is_dir_like() {
				ok_or_not_found!(engine::remove_dir(&task.target).await, return Ok(()));
				self.ops.out(task.id, FileOutDelete::Adv(1.into()));
			} else {
				ok_or_not_found!(engine::remove_file(&task.target).await, return Ok(()));
				self.ops.out(task.id, FileOutDelete::Adv(1.into()));
			}
			Ok(())
		}
		.await;

		ctx!(task, result)?;
		Ok(self.ops.out(task.id, FileOutDelete::Succ))
	}

	pub(crate) async fn trash(&self, task: FileInTrash) -> Result<(), FileOutTrash> {
		Ok(self.requeue(task, LOW))
	}

	pub(crate) async fn trash_do(&self, task: FileInTrash) -> Result<(), FileOutTrash> {
		ctx!(task, engine::trash(&task.target).await)?;
		Ok(self.ops.out(task.id, FileOutTrash::Succ))
	}

	pub(crate) async fn download(&self, task: FileInDownload) -> Result<(), FileOutDownload> {
		let id = task.id;

		super::traverse::<FileOutDownload, _, _>(
			task,
			async |_, dir, _| {
				let dir = dir.to_owned();
				tokio::task::spawn_blocking(move || _ = Cwd::ensure(dir.as_url())).await.ok();
				Ok(())
			},
			async |task, stat| {
				if stat.is_orphan() {
					Err(anyhow!("Failed to work on {task:?}: source of symlink doesn't exist"))?;
				}

				self.ops.out(id, FileOutDownload::New(false, stat.len));
				Ok(self.requeue(task, LOW))
			},
			|stat, err| self.ops.out(id, FileOutDownload::Deform(stat, err)),
			|_, stat, err| self.ops.out(id, FileOutDownload::Deform(stat, err)),
		)
		.await?;

		Ok(self.ops.out(id, FileOutDownload::Collected(Ok(()))))
	}

	pub(crate) async fn download_do(&self, task: FileInDownload) -> Result<(), FileOutDownloadDo> {
		let stat = task.stat.unwrap();

		let cache = ctx!(task, task.target.cache_entry(), "Cannot determine cache path")?;
		let successor = ctx!(task, Successor::new(&cache).await, "Cannot determine download cache")?;

		let rx = ctx!(task, engine::copy(&task.target, &successor, stat, false).await)?;
		match rx.total_with(|n| self.ops.out(task.id, FileOutDownloadDo::Adv(n))).await {
			Err(e) if e.kind() == NotFound => {
				warn!("Download task partially done: {task:?}");
				return Ok(self.ops.out(task.id, FileOutDownloadDo::Succ));
			}
			r => _ = ctx!(task, r)?,
		}

		if let Ok(rx) = Local::regular(&cache).remove_dir_all().await {
			rx.finish().await.ok();
		}

		ctx!(task, successor.replace(cache).await, "Cannot persist downloaded file")?;
		ctx!(task, Stamp::write(stat, task.target.as_url()).await)?;

		Ok(self.ops.out(task.id, FileOutDownloadDo::Succ))
	}

	pub(crate) async fn upload(&self, task: FileInUpload) -> Result<(), FileOutUpload> {
		let id = task.id;

		super::traverse::<FileOutUpload, _, _>(
			task,
			async |_, _, _| Ok(()),
			async |mut task, _| {
				if let Some(stat) = ctx!(task, task.changed_cache().await)? {
					self.ops.out(id, FileOutUpload::New(false, stat.len));
					self.requeue(task, LOW);
				}
				Ok(())
			},
			|stat, err| self.ops.out(id, FileOutUpload::Deform(stat, err)),
			|_, stat, err| self.ops.out(id, FileOutUpload::Deform(stat, err)),
		)
		.await?;

		Ok(self.ops.out(id, FileOutUpload::Collected(Ok(()))))
	}

	pub(crate) async fn upload_do(&self, mut task: FileInUpload) -> Result<(), FileOutUploadDo> {
		let stat = task.stat.unwrap();
		let cache = ctx!(task, task.cache.as_ref(), "Cannot determine cache path")?;

		let stamp = ctx!(task, Stamp::read(&task.target).await)?;
		ctx!(task, stamp.validate(stat, task.target.as_url()))?;

		let successor =
			ctx!(task, Successor::new(&task.target).await, "Cannot determine temporary upload path")?;
		let rx = ctx!(task, engine::copy(cache, &successor, stat.mode, false).await)?;
		ctx!(task, rx.total_with(|n| self.ops.out(task.id, FileOutUploadDo::Adv(n))).await)?;

		let stat = ctx!(task, Stat::from_url(&task.target).await, "Cannot stat original file")?;
		if !stamp.matches(stat) {
			Err(anyhow!("Failed to work on: {task:?}: remote file has changed during upload"))?;
		}

		task.target =
			ctx!(task, successor.replace(&task.target).await, "Cannot persist uploaded file")?;

		let stat = ctx!(task, Stat::from_url(&task.target).await, "Cannot stat uploaded file")?;
		ctx!(task, Stamp::write(stat, task.target.as_url()).await)?;

		Ok(self.ops.out(task.id, FileOutUploadDo::Succ(task.top.then_some(task.target))))
	}
}

impl File {
	#[inline]
	pub(crate) fn submit(&self, r#in: impl Into<FileIn>, priority: u8) {
		_ = self.tx.try_send(r#in.into(), priority);
	}

	#[inline]
	fn requeue(&self, r#in: impl Into<FileIn>, priority: u8) {
		_ = self.tx.try_send(r#in.into().into_doable(), priority);
	}
}

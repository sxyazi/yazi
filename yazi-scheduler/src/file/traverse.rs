use std::{collections::VecDeque, fmt::Debug, io::{self, ErrorKind}};

use anyhow::{Error, Result, bail};
use yazi_fs::{FsUrl, engine::{DirReader, FileHolder}, path::skip_url, stat::Stat};
use yazi_shared::{strand::StrandLike, url::{AsUrl, Url, UrlBuf, UrlLike}};
use yazi_vfs::{VfsStat, engine};

use crate::{ctx, file::{FileInCopy, FileInDownload, FileInHardlink, FileInMove, FileInUpload}};

pub(super) trait Traverse {
	fn from(&self) -> Url<'_>;

	fn to(&self) -> Option<Url<'_>>;

	fn stat(&mut self) -> &mut Option<Stat>;

	fn follow(&self) -> bool;

	fn spawn(&self, from: UrlBuf, to: Option<UrlBuf>, stat: Stat) -> Self;

	async fn init(&mut self) -> io::Result<Stat> {
		if self.stat().is_none() {
			*self.stat() = Some(Stat::from_dent(self.from(), None, self.follow()).await?)
		}
		Ok(self.stat().unwrap())
	}

	fn traversable(&self, stat: Stat) -> bool {
		let follow_symlink = stat.is_link() && self.follow();
		stat.is_dir() && (follow_symlink || !stat.is_indirect())
	}

	fn preserves_link(&self, stat: Stat) -> bool {
		stat.is_orphan() || (stat.is_indirect() && !self.follow())
	}

	async fn create_dir(&self, dir: Url<'_>) -> io::Result<()> {
		match engine::create_dir(dir).await {
			Err(e) if e.kind() == ErrorKind::AlreadyExists => {
				let lstat = engine::lstat(dir).await?;
				if lstat.is_dir() && !lstat.is_indirect() {
					Ok(())
				} else {
					Err(ErrorKind::NotADirectory.into())
				}
			}
			r => r,
		}
	}

	async fn guard_recursion(
		&self,
		src: Url<'_>,
		src_stat: Stat,
		root_lstat: &mut Option<Stat>,
	) -> Result<()> {
		let Some(root) = self.to() else { return Ok(()) };
		let root_lstat = match *root_lstat {
			Some(s) => s,
			None => *root_lstat.insert(engine::lstat(root).await?),
		};

		let same = if src_stat.ino != 0 && root_lstat.ino != 0 {
			src_stat.dev == root_lstat.dev && src_stat.ino == root_lstat.ino
		} else {
			engine::same_file(src, root).await?.is_same()
		};

		if same { bail!("Cannot copy, move, or hardlink a directory into itself") } else { Ok(()) }
	}
}

impl Traverse for FileInCopy {
	fn from(&self) -> Url<'_> { self.from.as_url() }

	fn to(&self) -> Option<Url<'_>> { Some(self.to.as_url()) }

	fn follow(&self) -> bool { self.follow }

	fn stat(&mut self) -> &mut Option<Stat> { &mut self.stat }

	fn spawn(&self, from: UrlBuf, to: Option<UrlBuf>, stat: Stat) -> Self {
		Self {
			id: self.id,
			from,
			to: to.unwrap(),
			follow: self.follow,
			force: self.force,
			stat: Some(stat),
		}
	}
}

impl Traverse for FileInMove {
	fn from(&self) -> Url<'_> { self.from.as_url() }

	fn to(&self) -> Option<Url<'_>> { Some(self.to.as_url()) }

	fn follow(&self) -> bool { self.follow }

	fn stat(&mut self) -> &mut Option<Stat> { &mut self.stat }

	fn spawn(&self, from: UrlBuf, to: Option<UrlBuf>, stat: Stat) -> Self {
		Self {
			id: self.id,
			from,
			to: to.unwrap(),
			follow: self.follow,
			force: self.force,
			stat: Some(stat),
			drop: self.drop.clone(),
		}
	}
}

impl Traverse for FileInHardlink {
	fn from(&self) -> Url<'_> { self.from.as_url() }

	fn to(&self) -> Option<Url<'_>> { Some(self.to.as_url()) }

	fn follow(&self) -> bool { self.follow }

	fn stat(&mut self) -> &mut Option<Stat> { &mut self.stat }

	fn spawn(&self, from: UrlBuf, to: Option<UrlBuf>, stat: Stat) -> Self {
		Self {
			id: self.id,
			from,
			to: to.unwrap(),
			follow: self.follow,
			force: self.force,
			top: false,
			stat: Some(stat),
		}
	}
}

impl Traverse for FileInDownload {
	fn from(&self) -> Url<'_> { self.target.as_url() }

	fn to(&self) -> Option<Url<'_>> { None }

	fn follow(&self) -> bool { true }

	fn stat(&mut self) -> &mut Option<Stat> { &mut self.stat }

	fn spawn(&self, from: UrlBuf, _to: Option<UrlBuf>, stat: Stat) -> Self {
		Self { id: self.id, target: from, stat: Some(stat) }
	}
}

impl Traverse for FileInUpload {
	fn from(&self) -> Url<'_> { self.target.as_url() }

	fn to(&self) -> Option<Url<'_>> { None }

	fn follow(&self) -> bool { true }

	fn stat(&mut self) -> &mut Option<Stat> { &mut self.stat }

	fn spawn(&self, from: UrlBuf, _to: Option<UrlBuf>, stat: Stat) -> Self {
		Self {
			id:     self.id,
			stat:   Some(stat),
			cache:  from.cache_entry(),
			target: from,
			top:    false,
		}
	}

	async fn init(&mut self) -> io::Result<Stat> {
		if self.stat.is_none() {
			self.stat = Some(Stat::from_dent(self.from(), None, self.follow()).await?)
		}
		if self.cache.is_none() {
			self.cache = self.target.cache_entry();
		}
		Ok(self.stat.unwrap())
	}
}

pub(super) async fn traverse<O, I, FR>(
	mut task: I,
	on_dir: impl AsyncFn(&I, Url, Stat) -> Result<()>,
	mut on_file: impl FnMut(I, Stat) -> FR,
	on_deform: impl Fn(Stat, Error),
	on_error: impl Fn(bool, Stat, Error),
) -> Result<(), O>
where
	O: From<Error>,
	I: Debug + Traverse,
	FR: Future<Output = Result<()>>,
{
	let stat = ctx!(task, task.init().await)?;
	if !task.traversable(stat) {
		return Ok(on_file(task, stat).await?);
	}

	let root = task.to();
	let mut root_lstat = None;
	let skip = task.from().components().count();
	let mut dirs = VecDeque::from([(task.from().to_owned(), stat)]);

	macro_rules! deform {
		($stat:expr, $result:expr, $fallback:expr; $($args:tt)*) => {
			match $result {
				Ok(v) => v,
				Err(e) => {
					on_deform($stat, Error::from(e).context(format!($($args)*)));
					$fallback
				}
			}
		};
		($stat:expr, $result:expr, $($args:tt)*) => {
			deform!($stat, $result, continue; $($args)*)
		};
	}
	macro_rules! err {
		($is_dir:expr, $stat:expr, $result:expr, $($args:tt)*) => {
			match $result {
				Ok(v) => v,
				Err(e) => {
					on_error($is_dir, $stat, e.context(format!($($args)*)));
					continue;
				}
			}
		};
	}

	while let Some((src, stat)) = dirs.pop_front() {
		let dest = if let Some(root) = root {
			let s = skip_url(&src, skip);
			deform!(stat, root.try_join(&s), "Cannot join {root} with {}", s.display()).into()
		} else {
			src.as_cow()
		};

		err!(true, stat, on_dir(&task, dest.as_url(), stat).await, "Cannot process directory {dest}");
		ctx!(task, task.guard_recursion(src.as_url(), stat, &mut root_lstat).await)?;

		let mut it = deform!(stat, engine::read_dir(&src).await, "Cannot read directory {src}");
		while let Some(dent) = it.next().await.transpose() {
			let dent =
				deform!(Stat::from_dummy(&dest, None), dent, break; "Cannot read directory {dest}");
			let from = dent.url();
			let stat = deform!(
				Stat::from_dummy(&from, dent.file_type().await.ok()),
				Stat::from_dent(&from, Some(&dent), task.follow()).await,
				"Cannot get metadata for {from}"
			);

			if task.traversable(stat) {
				dirs.push_back((from, stat));
				continue;
			}

			let to = if root.is_some() {
				let name = from.name().unwrap();
				Some(deform!(stat, dest.try_join(name), "Cannot join {dest} with {}", name.display()))
			} else {
				None
			};

			err!(false, stat, on_file(task.spawn(from, to, stat), stat).await, "Cannot process file");
		}
	}

	Ok(())
}

use std::{fs, io::{self, ErrorKind}, mem, path::PathBuf};

use tokio::{sync::mpsc, task::spawn_blocking};
use yazi_macro::ok_or_not_found;
use yazi_shared::url::UrlLike;
use yazi_shim::{OptionExt, tokio::SenderExt};

use super::Progress;
use crate::{engine::{Attrs, Successor, Transit, local::Local}, identity::Identity, stat::{Stat, StatMode}};

pub struct Copier {
	pub(super) from:  PathBuf,
	pub(super) to:    PathBuf,
	pub(super) attrs: Attrs,
	replace:          bool,

	pub(super) tx:       mpsc::Sender<io::Result<u64>>,
	pub(super) progress: Progress,

	#[cfg(target_os = "macos")]
	pub(super) state:   super::Copystate,
	#[cfg(target_os = "macos")]
	pub(super) error:   Option<io::Error>,
	#[cfg(target_os = "macos")]
	pub(super) retries: u8,
}

impl Copier {
	pub(crate) fn new(
		from: impl Into<PathBuf>,
		to: impl Into<PathBuf>,
		attrs: Attrs,
		replace: bool,
		tx: mpsc::Sender<io::Result<u64>>,
	) -> io::Result<Self> {
		Ok(Self {
			from: from.into(),
			to: to.into(),
			attrs,
			replace,
			tx,

			progress: Progress::default(),

			#[cfg(target_os = "macos")]
			state: super::Copystate::new()?,
			#[cfg(target_os = "macos")]
			error: None,
			#[cfg(target_os = "macos")]
			retries: 0,
		})
	}

	pub(crate) fn spawn(self, rx: mpsc::Receiver<io::Result<u64>>) -> Transit {
		let tx = self.tx.clone();

		let handle = spawn_blocking(move || {
			let result = self.work();

			if !matches!(result, Ok(0)) {
				tx.blocking_send(result).ok();
			}
		});

		Transit::new(rx, handle)
	}

	pub(crate) fn work(mut self) -> io::Result<u64> {
		let replacement = self.prepare()?;

		loop {
			self.tx.ensure_open()?;

			match self.copy() {
				Err(e) if self.retry(&e) => self.reset()?,
				r => break r?,
			}
		}

		if let Some((successor, to)) = replacement {
			successor.replace(to)?;
		}

		Ok(self.progress.remaining())
	}

	fn prepare(&mut self) -> io::Result<Option<(Successor, PathBuf)>> {
		self.tx.ensure_open()?;
		if !self.replace {
			return Ok(None);
		}

		let meta = ok_or_not_found!(fs::symlink_metadata(&self.to), return Ok(None));
		let lstat = Stat::new(self.to.file_name().unwrap_or_default(), meta);

		if lstat.is_indirect() {
			if Identity::same_entry_any(&self.from, [self.to.as_path()]).and_then(bool::try_from)? {
				return Err(io::Error::new(ErrorKind::InvalidInput, "Cannot copy a link onto itself"));
			}

			let successor = Successor::new(&self.to)?;
			let to =
				mem::replace(&mut self.to, successor.as_local().owned().ok_or(ErrorKind::InvalidInput)?);
			return Ok(Some((successor, to)));
		} else if !lstat.contains(StatMode::U_WRITE) && lstat.is_file() {
			Local::set_mode(&self.to, lstat.mode | StatMode::U_WRITE)?;
		}

		Ok(None)
	}
}

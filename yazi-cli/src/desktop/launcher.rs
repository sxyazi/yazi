#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::{ffi::{OsStr, OsString}, path::PathBuf, process::{Command, Stdio}};

use anyhow::Result;

use super::Terminal;

pub struct Launcher;

impl Launcher {
	pub(super) fn open(path: PathBuf) -> Result<()> {
		let terminal = Terminal::configured()?;

		let mut cmd = terminal.command()?;
		cmd.arg(Self::entry(terminal.escape(path)));
		cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;

		Ok(())
	}

	pub(super) fn open_here(path: PathBuf) -> Result<()> {
		let mut cmd = Command::new("yazi");
		cmd.arg(Self::entry(path));

		#[cfg(unix)]
		{
			Err(cmd.exec().into())
		}
		#[cfg(windows)]
		std::process::exit(cmd.status()?.code().unwrap_or(1));
	}

	pub(super) fn entry(path: impl AsRef<OsStr>) -> OsString {
		OsString::from_iter(["regular://".as_ref(), path.as_ref()])
	}

	#[cfg(target_os = "linux")]
	pub async fn command() -> Result<tokio::process::Command> {
		tokio::task::spawn_blocking(|| Ok(Terminal::configured()?.command()?.into())).await?
	}
}

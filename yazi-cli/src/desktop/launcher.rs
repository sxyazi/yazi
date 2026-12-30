#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::{path::{Path, PathBuf}, process::{Command, Stdio}};

use anyhow::Result;
use percent_encoding::{NON_ALPHANUMERIC, percent_encode};

use super::Terminal;

pub struct Launcher;

impl Launcher {
	pub(super) fn open(path: PathBuf) -> Result<()> {
		let terminal = Terminal::configured()?;

		let mut cmd = terminal.command()?;
		cmd.arg(terminal.entry(&path));
		cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;

		Ok(())
	}

	pub(super) fn open_here(path: PathBuf) -> Result<()> {
		let mut cmd = Command::new("yazi");
		cmd.arg(Self::entry("regular~://", &path));

		#[cfg(unix)]
		return Err(cmd.exec().into());
		#[cfg(windows)]
		std::process::exit(cmd.status()?.code().unwrap_or(1));
	}

	pub(super) fn entry(prefix: &str, path: &Path) -> String {
		format!("{prefix}{}", percent_encode(path.as_os_str().as_encoded_bytes(), NON_ALPHANUMERIC))
	}

	#[cfg(target_os = "linux")]
	pub async fn command() -> Result<tokio::process::Command> {
		tokio::task::spawn_blocking(|| Ok(Terminal::configured()?.command()?.into())).await?
	}
}

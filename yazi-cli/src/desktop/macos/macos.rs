use std::process::{Command, Stdio};

use anyhow::{Result, ensure};
use tokio::task;
use yazi_macro::outln;

use super::{Handlers, ViewerBundle};
use crate::desktop::{CommandDesktop, Launcher, Terminal};

pub(super) const BUNDLE_ID: &str = "io.github.sxyazi.yazi.viewer";

impl CommandDesktop {
	pub(crate) async fn run(self) -> Result<()> {
		task::spawn_blocking(move || match self {
			Self::Enable => {
				Terminal::configure()?;
				Self::enable()
			}
			Self::Disable => Self::disable(),
			Self::Status => Self::status(),
			Self::Open { path, here: false } => Launcher::open(path),
			Self::Open { path, here: true } => Launcher::open_here(path),
		})
		.await?
	}

	fn enable() -> Result<()> {
		let ours = Handlers::ours();
		let current = Handlers::current()?;

		current.backup()?;

		ViewerBundle::install()?;
		current.replace(&current, ours)
	}

	fn disable() -> Result<()> {
		let ours = Handlers::ours();
		let previous = Handlers::previous()?;

		Handlers::current()?.replace(ours, &previous)?;

		let restored = Handlers::current()?;
		ensure!(!restored.has_ours(), "Failed to unregister Yazi as the default file manager");

		ViewerBundle::uninstall()?;
		Handlers::remove_backup()
	}

	fn status() -> Result<()> {
		let status = if &Handlers::current()? == Handlers::ours() { "enabled" } else { "disabled" };
		Ok(outln!("File manager: {status}")?)
	}
}

pub(super) fn run_command(cmd: &mut Command) -> Result<()> {
	let out = cmd.stdout(Stdio::null()).output()?;
	ensure!(
		out.status.success(),
		"{:?}: {}",
		cmd.get_program(),
		String::from_utf8_lossy(&out.stderr)
	);
	Ok(())
}

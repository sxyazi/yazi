use anyhow::Result;
use tokio::task;
use yazi_macro::outln;

use super::Association;
use crate::desktop::{CommandDesktop, Launcher, Terminal};

impl CommandDesktop {
	pub(crate) async fn run(self) -> Result<()> {
		task::spawn_blocking(move || match self {
			Self::Enable => {
				Terminal::configure()?;
				Association::enable()
			}
			Self::Disable => Association::disable(),
			Self::Status => Self::status(),
			Self::Open { path, here: false } => Launcher::open(path),
			Self::Open { path, here: true } => Launcher::open_here(path),
		})
		.await?
	}

	fn status() -> Result<()> {
		let status = if Association::is_enabled()? { "enabled" } else { "disabled" };
		Ok(outln!("File manager: {status}")?)
	}
}

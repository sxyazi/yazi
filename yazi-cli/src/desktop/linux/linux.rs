use anyhow::Result;
use tokio::{process::Command, task};
use yazi_macro::{errln, outln};
use zbus::{Connection, fdo::DBusProxy};

use super::{Dbus, FileManager, Integration, Portal};
use crate::desktop::{CommandDesktop, Launcher, Terminal};

impl CommandDesktop {
	pub(crate) async fn run(self) -> Result<()> {
		match self {
			Self::Open { path, here } => {
				return task::spawn_blocking(move || {
					if here { Launcher::open_here(path) } else { Launcher::open(path) }
				})
				.await?;
			}
			Self::Serve { portal: false } => return Dbus::FileManager.serve().await,
			Self::Serve { portal: true } => return Dbus::Portal.serve().await,
			Self::Enable | Self::Disable => Self::configure(self.is_enable()).await?,
			Self::Status => {}
		}

		self.report_dbus().await?;
		Self::report_viewer().await
	}

	async fn configure(enable: bool) -> Result<()> {
		task::spawn_blocking(move || {
			if enable {
				Terminal::configure()?;
				Integration::enable()
			} else {
				Integration::disable()
			}
		})
		.await??;

		let conn = Connection::session().await?;
		let bus = DBusProxy::new(&conn).await?;

		bus.reload_config().await?;
		Dbus::stop(&conn).await?;

		if Portal::refresh(&bus).await.is_err() {
			errln!("Restart xdg-desktop-portal or sign in again to reload the chooser")?;
		}

		Ok(())
	}

	async fn report_dbus(&self) -> Result<()> {
		let conn = Connection::session().await?;
		let bus = DBusProxy::new(&conn).await?;
		let manager = FileManager::status(&bus, self.is_enable()).await?;
		outln!("FileManager1: {manager}")?;

		let chooser = Portal::status(&bus).await?;
		Ok(outln!("File chooser: {chooser}")?)
	}

	async fn report_viewer() -> Result<()> {
		let viewer =
			match Command::new("xdg-mime").args(["query", "default", "inode/directory"]).output().await {
				Ok(out) if out.status.success() && out.stdout.trim_ascii() == b"yazi.desktop" => "enabled",
				Ok(out) if out.status.success() => "disabled",
				_ => "unknown",
			};
		Ok(outln!("File viewer: {viewer}")?)
	}
}

use anyhow::Result;
use tokio::{process::Command, task};
use yazi_macro::{errln, outln};
use zbus::{Connection, fdo::DBusProxy};

use super::{Dbus, FileManager, Integration, Portal};
use crate::desktop::{CommandDesktop, Launcher, Terminal};

impl CommandDesktop {
	pub(crate) async fn run(self) -> Result<()> {
		if let Self::Open { path, here } = self {
			return task::spawn_blocking(move || {
				if here { Launcher::open_here(path) } else { Launcher::open(path) }
			})
			.await?;
		}

		if let Self::Serve { portal } = self {
			let service = if portal { Dbus::Portal } else { Dbus::FileManager };
			return service.serve().await;
		}

		if self.is_enable() {
			Self::configure(true).await?;
		} else if self.is_disable() {
			Self::configure(false).await?;
		}

		Self::report_viewer().await?;
		Self::report_dbus().await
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
		DBusProxy::new(&conn).await?.reload_config().await?;
		Dbus::stop(&conn).await?;

		if !Command::new("systemctl")
			.args(["--user", "try-restart", "xdg-desktop-portal.service"])
			.status()
			.await
			.is_ok_and(|s| s.success())
		{
			errln!("Restart xdg-desktop-portal or sign in again to reload the chooser")?;
		}

		Ok(())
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

	async fn report_dbus() -> Result<()> {
		let conn = Connection::session().await?;
		let bus = DBusProxy::new(&conn).await?;
		let manager = FileManager::status(&bus).await?;
		outln!("FileManager1: {manager}")?;

		let chooser = Portal::status(&bus).await?;
		outln!("File chooser: {chooser}")?;
		Ok(())
	}
}

use std::{env, path::PathBuf};

use anyhow::{Context, Result, ensure};
use yazi_fs::Xdg;
use zbus::{Connection, Proxy, proxy::MethodFlags};

use super::{FileManager, Portal};

#[derive(Clone, Copy, strum::EnumIs, strum::IntoStaticStr)]
#[strum(const_into_str)]
pub(super) enum Dbus {
	#[strum(serialize = "org.freedesktop.FileManager1")]
	FileManager,
	#[strum(serialize = "org.freedesktop.impl.portal.desktop.yazi")]
	Portal,
}

impl Dbus {
	const INTERFACE: &str = "org.yazi.Desktop";
	pub(super) const MARKER: &str = "# Managed by Yazi\n";
	const PATH: &str = "/org/yazi/Desktop";

	pub(super) fn path(&self) -> PathBuf {
		Xdg::data_dir().join(format!("dbus-1/services/{}.service", self.into_str()))
	}

	pub(super) fn plan() -> Result<[String; 2]> {
		let ya = env::current_exe()?;
		let ya = ya.to_str().context("D-Bus requires UTF-8 executable paths")?;
		ensure!(!ya.contains(['\n', '\r', '\\', '"']), "Unsupported D-Bus executable path: {ya}");

		Ok([Self::FileManager, Self::Portal].map(|service| {
			let marker = Self::MARKER;
			let name = service.into_str();
			let flag = if service.is_portal() { " --portal" } else { "" };
			format!("{marker}[D-BUS Service]\nName={name}\nExec=\"{ya}\" desktop serve{flag}\n")
		}))
	}

	pub(super) async fn serve(self) -> Result<()> {
		let conn = Connection::session().await?;
		conn.object_server().at(Self::PATH, self).await?;

		match self {
			Self::FileManager => FileManager.serve(conn).await,
			Self::Portal => Ok(
				ashpd::backend::Builder::new(self.into_str())?
					.file_chooser(Portal)
					.build_with_connection(conn)
					.await?,
			),
		}
	}

	pub(super) async fn stop(conn: &Connection) -> Result<()> {
		let flags = MethodFlags::NO_AUTO_START | MethodFlags::NO_REPLY_EXPECTED;
		for name in ["org.yazi.FileManager1", Self::Portal.into_str()] {
			Proxy::new(conn, name, Self::PATH, Self::INTERFACE)
				.await?
				.call_with_flags::<_, _, ()>("Quit", flags, &())
				.await?;
		}
		Ok(())
	}
}

#[zbus::interface(name = "org.yazi.Desktop")]
impl Dbus {
	async fn quit(&self, #[zbus(connection)] conn: &Connection) {
		if let Err(e) = conn.clone().close().await {
			eprintln!("Cannot close D-Bus connection: {e}");
		}
	}
}

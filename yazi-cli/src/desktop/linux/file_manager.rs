use std::path::PathBuf;

use anyhow::Result;
use url::Url;
use yazi_shim::vec::VecExt;
use zbus::{Connection, fdo::{self, DBusProxy}};

use super::{Dbus, ViewerMode};
use crate::desktop::Launcher;

pub(super) struct FileManager;

impl FileManager {
	pub async fn serve(self, conn: Connection) -> Result<()> {
		conn.object_server().at("/org/freedesktop/FileManager1", self).await?;
		conn.request_name(Dbus::FileManager.into_str()).await?;
		conn.request_name("org.yazi.FileManager1").await?;
		conn.closed().await;
		Ok(())
	}

	async fn show(uris: Vec<&str>, mode: ViewerMode) -> fdo::Result<()> {
		let paths = uris.into_iter().take(9).map(Self::local_path).collect::<fdo::Result<Vec<_>>>()?;
		let Some(paths) = paths.non_empty() else { return Ok(()) };

		let mut cmd = Launcher::command().await.map_err(|e| fdo::Error::Failed(e.to_string()))?;
		mode.configure(&mut cmd, &paths);

		let mut child = cmd.spawn().map_err(|e| fdo::Error::Failed(e.to_string()))?;
		tokio::spawn(async move { child.wait().await });

		Ok(())
	}

	pub(super) async fn status(bus: &DBusProxy<'_>, hint: bool) -> Result<String> {
		let Ok(owner) = bus.get_name_owner(Dbus::FileManager.into_str().try_into()?).await else {
			return Ok(if Dbus::FileManager.path().exists() { "inactive" } else { "disabled" }.into());
		};

		let ours = bus.get_name_owner("org.yazi.FileManager1".try_into()?).await;
		if ours.is_ok_and(|ours| ours == owner) {
			return Ok("Yazi".into());
		}

		let mut provider = match Dbus::executable(bus, &owner).await {
			Ok(ref path) if let Some(name) = path.file_name() => name.to_string_lossy().into_owned(),
			_ => "another provider".into(),
		};
		provider.push_str(if hint { " (quit for Yazi to take over)" } else { "" });

		Ok(provider)
	}

	fn local_path(uri: &str) -> fdo::Result<PathBuf> {
		Url::parse(uri)
			.ok()
			.filter(|u| u.scheme() == "file")
			.and_then(|u| u.to_file_path().ok())
			.ok_or_else(|| fdo::Error::InvalidArgs(format!("Expected a local file URI: {uri}")))
	}
}

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
	async fn show_folders(&self, uris: Vec<&str>, _startup_id: &str) -> fdo::Result<()> {
		Self::show(uris, ViewerMode::Enter).await
	}

	async fn show_items(&self, uris: Vec<&str>, _startup_id: &str) -> fdo::Result<()> {
		Self::show(uris, ViewerMode::Reveal).await
	}

	async fn show_item_properties(&self, uris: Vec<&str>, _startup_id: &str) -> fdo::Result<()> {
		Self::show(uris, ViewerMode::Spot).await
	}
}

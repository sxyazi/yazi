use std::{path::PathBuf, process::Stdio, time::Duration};

use anyhow::{Result, ensure};
use ashpd::{MaybeAppID, PortalError, WindowIdentifierType, async_trait::async_trait, backend::{self, file_chooser::FileChooserImpl, request::RequestImpl}, desktop::{HandleToken, file_chooser::{OpenFileOptions, SaveFileOptions, SaveFilesOptions, SelectedFiles}}};
use tokio::{process::Command, task, time};
use zbus::{fdo::{self, DBusProxy}, names::OwnedUniqueName};

use super::{Chooser, Dbus, Integration};

pub(super) struct Portal;

impl Portal {
	pub(super) async fn status(bus: &DBusProxy<'_>) -> Result<&'static str> {
		let name = Dbus::Portal.into_str();
		Ok(if !task::spawn_blocking(Integration::configured).await?? {
			"disabled"
		} else if bus.name_has_owner(name.try_into()?).await? {
			"running"
		} else if bus.list_activatable_names().await?.into_iter().any(|n| n == name) {
			"configured"
		} else {
			"disabled"
		})
	}

	pub(super) async fn refresh(bus: &DBusProxy<'_>) -> Result<()> {
		let Some(owner) = Self::desktop_owner(bus).await? else { return Ok(()) };
		let exe = Dbus::executable(bus, &owner).await;

		if Self::restart(bus, &owner).await? {
			return Ok(());
		}

		Self::replace(bus, &owner, exe?).await
	}

	async fn restart(bus: &DBusProxy<'_>, owner: &OwnedUniqueName) -> Result<bool> {
		let _ = Command::new("systemctl")
			.args(["--user", "try-restart", "xdg-desktop-portal.service"])
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.status()
			.await;
		Ok(Self::desktop_owner(bus).await?.is_some_and(|now| now != *owner))
	}

	async fn replace(bus: &DBusProxy<'_>, owner: &OwnedUniqueName, exe: PathBuf) -> Result<()> {
		ensure!(exe.ends_with("xdg-desktop-portal"), "Unexpected portal executable: {exe:?}");
		let mut child = Command::new(exe)
			.arg("--replace")
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()?;

		time::timeout(Duration::from_secs(5), async {
			while Self::desktop_owner(bus).await?.is_none_or(|now| now == *owner) {
				ensure!(child.try_wait()?.is_none(), "xdg-desktop-portal exited before replacement");
				time::sleep(Duration::from_millis(100)).await;
			}
			Ok(())
		})
		.await?
	}

	async fn desktop_owner(bus: &DBusProxy<'_>) -> Result<Option<OwnedUniqueName>> {
		Ok(match bus.get_name_owner("org.freedesktop.portal.Desktop".try_into()?).await {
			Err(fdo::Error::NameHasNoOwner(_)) => None,
			result => Some(result?),
		})
	}

	fn error(err: anyhow::Error) -> PortalError {
		err.downcast().unwrap_or_else(|e| PortalError::Failed(format!("{e:#}")))
	}
}

#[async_trait]
impl RequestImpl for Portal {
	async fn close(&self, _: HandleToken) {}
}

#[async_trait]
impl FileChooserImpl for Portal {
	async fn open_file(
		&self,
		_: HandleToken,
		_: Option<MaybeAppID>,
		_: Option<WindowIdentifierType>,
		_: &str,
		opt: OpenFileOptions,
	) -> backend::Result<SelectedFiles> {
		Chooser::from(&opt).choose().await.map_err(Self::error)
	}

	async fn save_file(
		&self,
		_: HandleToken,
		_: Option<MaybeAppID>,
		_: Option<WindowIdentifierType>,
		_: &str,
		opt: SaveFileOptions,
	) -> backend::Result<SelectedFiles> {
		Chooser::from(&opt).choose().await.map_err(Self::error)
	}

	async fn save_files(
		&self,
		_: HandleToken,
		_: Option<MaybeAppID>,
		_: Option<WindowIdentifierType>,
		_: &str,
		opt: SaveFilesOptions,
	) -> backend::Result<SelectedFiles> {
		Chooser::from(&opt).choose().await.map_err(Self::error)
	}
}

use anyhow::Result;
use ashpd::{MaybeAppID, PortalError, WindowIdentifierType, async_trait::async_trait, backend::{self, file_chooser::FileChooserImpl, request::RequestImpl}, desktop::{HandleToken, file_chooser::{OpenFileOptions, SaveFileOptions, SaveFilesOptions, SelectedFiles}}};
use tokio::task;
use zbus::fdo::DBusProxy;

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

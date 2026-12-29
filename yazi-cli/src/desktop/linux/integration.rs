use std::{env, fs, path::PathBuf, sync::LazyLock};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use yazi_fs::{Xdg, ok_or_not_found};
use yazi_shim::StrExt;

use super::{ConfigEdit, ConfigKey, Dbus};

const DESKTOP: &str = include_str!("yazi.desktop");

static STATE: LazyLock<PathBuf> = LazyLock::new(|| Xdg::state_dir().join("desktop.json"));

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Integration {
	manager: Option<String>,
	mime:    Option<String>,
	portal:  Option<String>,
}

impl Integration {
	pub(super) fn enable() -> Result<()> {
		let path = Dbus::FileManager.path();
		let [manager, service] = Dbus::plan()?;

		// Load the previous backup and locate the shared configuration files to take over.
		let mut backup = Self::load()?.unwrap_or_default();
		let (mime, portal) = Self::config_edits(true)?;

		// Preserve the latest non-Yazi settings before replacing the shared service.
		match ConfigEdit::read(&path)? {
			Some(now) if now.starts_with(Dbus::MARKER) => {}
			now => backup.manager = now,
		}
		mime.backup(&mut backup.mime)?;
		portal.backup(&mut backup.portal)?;
		ConfigEdit::write(STATE.as_path(), &serde_json::to_string(&backup)?)?;
		ConfigEdit::write(&path, &manager)?;

		// Install the Yazi-owned files for application discovery and D-Bus activation.
		let descriptor = format!(
			"[portal]\nDBusName={}\nInterfaces={};\n",
			Dbus::Portal.into_str(),
			ConfigKey::PORTAL.name
		);
		for (path, content) in Self::owned_paths().into_iter().zip([&*service, DESKTOP, &descriptor]) {
			ConfigEdit::write(&path, content)?;
		}

		// Select Yazi as the default file manager and file chooser after installing its providers.
		mime.apply()?;
		portal.apply()
	}

	pub(super) fn disable() -> Result<()> {
		let path = Dbus::FileManager.path();
		let backup = Self::load()?.unwrap_or_default();

		// Restore the previous shared settings before removing the Yazi providers.
		let (mime, portal) = Self::config_edits(false)?;
		portal.restore(backup.portal.as_deref())?;
		mime.restore(backup.mime.as_deref())?;

		// Remove the Yazi-owned files in reverse installation order.
		for path in Self::owned_paths().into_iter().rev() {
			ok_or_not_found(fs::remove_file(path))?;
		}

		// Restore the previous FileManager service only if Yazi still owns it.
		if ConfigEdit::read(&path)?.is_some_and(|s| s.starts_with(Dbus::MARKER)) {
			match backup.manager {
				Some(old) => ConfigEdit::write(&path, &old)?,
				None => fs::remove_file(path)?,
			}
		}

		// Discard the backup only after the preceding restoration succeeds.
		Ok(ok_or_not_found(fs::remove_file(STATE.as_path()))?)
	}

	pub fn configured() -> Result<bool> {
		if Self::load()?.is_none() {
			return Ok(false);
		}

		Ok(Self::config_edits(false)?.1.is_applied()? && Dbus::Portal.path().is_file())
	}

	fn config_edits(inherit: bool) -> Result<(ConfigEdit, ConfigEdit)> {
		let config = Xdg::config_home();

		// Extract valid desktop names from XDG_CURRENT_DESKTOP (e.g. Budgie:GNOME -> budgie, gnome).
		let mut desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
		desktop.make_ascii_lowercase();
		let desktops = desktop.split(':').filter(|s| s.is_filename());

		// Select the MIME defaults file to edit, preferring desktop-specific settings.
		let mime = desktops
			.clone()
			.map(|d| config.join(format!("{d}-mimeapps.list")))
			.find(|p| p.is_file())
			.unwrap_or_else(|| config.join("mimeapps.list"));

		// Select the portal config to edit, inheriting vendor defaults only when no local config exists.
		let portals: Vec<_> = desktops
			.map(|d| format!("xdg-desktop-portal/{d}-portals.conf"))
			.chain(["xdg-desktop-portal/portals.conf".into()])
			.collect();
		let portal = match portals.iter().map(|n| config.join(n)).find(|p| p.is_file()) {
			Some(p) => p,
			None if inherit => Self::inherit_portal(&portals)?,
			None => config.join(&portals[0]),
		};

		Ok((ConfigEdit::new(mime, ConfigKey::MIME), ConfigEdit::new(portal, ConfigKey::PORTAL)))
	}

	fn owned_paths() -> [PathBuf; 3] {
		[
			Dbus::Portal.path(),
			Xdg::data_dir().join("applications/yazi.desktop"),
			Xdg::data_dir().join("xdg-desktop-portal/portals/yazi.portal"),
		]
	}

	fn inherit_portal(portals: &[String]) -> Result<PathBuf> {
		let config = Xdg::config_home();

		// Use the highest-priority portal configuration path for the user override.
		let path = config.join(&portals[0]);
		if path.try_exists()? {
			return Ok(path);
		}

		let config_dirs = env::var_os("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".into());
		let data_dirs =
			env::var_os("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());

		// Find the effective portal configuration to inherit, following XDG lookup order.
		let base = [config.to_owned()]
			.into_iter()
			.chain(env::split_paths(&config_dirs))
			.chain(["/etc".into(), Xdg::data_dir().to_owned()])
			.chain(env::split_paths(&data_dirs))
			.filter(|p| p.is_absolute())
			.flat_map(|p| portals.iter().map(move |x| p.join(x)))
			.find(|p| p.is_file());

		// A desktop-specific override can shadow the entire vendor configuration.
		if let Some(base) = base {
			ConfigEdit::write(&path, &fs::read_to_string(base)?)?;
		}

		Ok(path)
	}

	fn load() -> Result<Option<Self>> {
		Ok(serde_json::from_slice(&ok_or_not_found(fs::read(STATE.as_path()))?).ok())
	}
}

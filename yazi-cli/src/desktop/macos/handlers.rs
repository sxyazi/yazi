use std::{fs, path::{Path, PathBuf}, process::Command, sync::LazyLock};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use yazi_fs::{Xdg, ok_or_not_found};

use super::{ViewerBundle, macos::{BUNDLE_ID, run_command}};

static STATE: LazyLock<PathBuf> = LazyLock::new(|| Xdg::state_dir().join("desktop.json"));

#[derive(Default, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct Handlers {
	viewer: Option<String>,
	folder: Option<PathBuf>,
}

impl Handlers {
	pub(super) fn ours() -> &'static Self {
		static OURS: LazyLock<Handlers> = LazyLock::new(|| Handlers {
			viewer: Some(BUNDLE_ID.into()),
			folder: Some(ViewerBundle::path().clone()),
		});
		&OURS
	}

	pub(super) fn current() -> Result<Self> { Ok(serde_json::from_slice(&Self::viewer(None)?)?) }

	pub(super) fn previous() -> Result<Self> {
		let bytes = ok_or_not_found(fs::read(STATE.as_path()))?;
		Ok(serde_json::from_slice(&bytes).unwrap_or_default())
	}

	pub(super) fn backup(&self) -> Result<()> {
		fs::create_dir_all(Xdg::state_dir())?;

		let ours = Self::ours();
		let mut backup = Self::previous()?;
		if self.viewer != ours.viewer {
			backup.viewer.clone_from(&self.viewer);
		}
		if self.folder != ours.folder {
			backup.folder.clone_from(&self.folder);
		}

		Ok(fs::write(STATE.as_path(), serde_json::to_vec(&backup)?)?)
	}

	pub(super) fn replace(&self, from: &Self, to: &Self) -> Result<()> {
		if self.viewer == from.viewer && self.viewer != to.viewer {
			let mut cmd = Command::new("/usr/bin/defaults");
			run_command(match &to.viewer {
				Some(id) => cmd.args(["write", "-g", "NSFileViewer", "-string", id]),
				None => cmd.args(["delete", "-g", "NSFileViewer"]),
			})?;
		}

		if self.folder == from.folder && self.folder != to.folder {
			Self::viewer(Some(to.folder.as_deref().unwrap_or(Path::new(""))))?;
		}
		Ok(())
	}

	pub(super) fn has_ours(&self) -> bool {
		let ours = Self::ours();
		self.viewer == ours.viewer || self.folder == ours.folder
	}

	pub(super) fn remove_backup() -> Result<()> {
		Ok(ok_or_not_found(fs::remove_file(STATE.as_path()))?)
	}

	fn viewer(folder: Option<&Path>) -> Result<Vec<u8>> {
		run_command(
			Command::new("/usr/bin/osascript")
				.args(["-l", "JavaScript", "-e", include_str!("viewer.js")])
				.args(folder),
		)
	}
}

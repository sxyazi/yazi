use std::{ffi::OsString, path::PathBuf};

use tokio::process::Command;

#[derive(strum::Display, strum::EnumIs)]
pub(super) enum ViewerMode {
	Enter,
	Reveal,
	Spot,
}

impl ViewerMode {
	pub(super) fn configure(&self, cmd: &mut Command, paths: &[PathBuf]) {
		let prefix = if self.is_enter() { "go://auto/" } else { "go://reveal/" };

		cmd.arg("--").env("YAZI_DESKTOP", self.to_string());
		cmd.args(paths.iter().map(|p| OsString::from_iter([prefix.as_ref(), p.as_os_str()])));
	}
}

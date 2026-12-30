use std::{env, ffi::OsString, path::Path};

use anyhow::{Context, Result, ensure};
use ashpd::desktop::file_chooser::{OpenFileOptions, SaveFileOptions, SaveFilesOptions, SelectedFiles};
use tokio::fs;
use yazi_fs::temp_file;

use super::ChooserMode;
use crate::desktop::Launcher;

pub(super) struct Chooser<'a> {
	mode:  ChooserMode<'a>,
	start: Option<&'a Path>,
}

impl<'a> From<&'a OpenFileOptions> for Chooser<'a> {
	fn from(opt: &'a OpenFileOptions) -> Self {
		let mode = match (opt.directory().unwrap_or_default(), opt.multiple().unwrap_or_default()) {
			(false, false) => ChooserMode::File,
			(false, true) => ChooserMode::Files,
			(true, false) => ChooserMode::Directory,
			(true, true) => ChooserMode::Directories,
		};
		Self { mode, start: opt.current_folder().map(AsRef::as_ref) }
	}
}

impl<'a> From<&'a SaveFileOptions> for Chooser<'a> {
	fn from(opt: &'a SaveFileOptions) -> Self {
		let current = opt.current_file().map(AsRef::as_ref);
		let start = current.and_then(Path::parent).or(opt.current_folder().map(AsRef::as_ref));
		let name = opt.current_name().or_else(|| current?.file_name()?.to_str());
		Self { mode: ChooserMode::Save(name.unwrap_or_default()), start }
	}
}

impl<'a> From<&'a SaveFilesOptions> for Chooser<'a> {
	fn from(opt: &'a SaveFilesOptions) -> Self {
		Self {
			mode:  ChooserMode::SaveMany(opt.files()),
			start: opt.current_folder().map(AsRef::as_ref),
		}
	}
}

impl Chooser<'_> {
	pub(super) async fn choose(self) -> Result<SelectedFiles> {
		let tmp = temp_file(&env::temp_dir())?;

		let mut cmd = Launcher::command().await?;
		cmd
			.kill_on_drop(true)
			.env("YAZI_DESKTOP", self.mode.to_string())
			.arg(OsString::from_iter(["--chooser-file=url:".as_ref(), tmp.as_os_str()]));

		let start = self.start.filter(|p| p.is_absolute()).map(Into::into).or_else(dirs::home_dir);
		let start = start.context("Missing home directory")?;

		let status = cmd.arg(Launcher::entry("regular~://", &start)).status().await?;
		ensure!(status.success(), "Terminal exited with {status}");

		self.mode.encode_selection(&fs::read(&*tmp).await?).await
	}
}

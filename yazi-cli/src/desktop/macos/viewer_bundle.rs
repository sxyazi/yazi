use std::{env, fs, os::unix::fs::symlink, path::PathBuf, process::Command, sync::LazyLock};

use anyhow::Result;
use serde_json::json;
use yazi_fs::{Xdg, ok_or_not_found};

use super::macos::{BUNDLE_ID, run_command};

pub(super) struct ViewerBundle;

impl ViewerBundle {
	pub(super) fn install() -> Result<()> {
		Self::uninstall()?;
		Self::create()?;
		Self::configure()?;
		Self::register()
	}

	pub(super) fn uninstall() -> Result<()> { Ok(ok_or_not_found(fs::remove_dir_all(Self::path()))?) }

	pub(super) fn path() -> &'static PathBuf {
		static PATH: LazyLock<PathBuf> = LazyLock::new(|| Xdg::state_dir().join("Yazi.app"));
		&PATH
	}

	fn create() -> Result<()> {
		let path = Self::path();

		run_command(
			Command::new("/usr/bin/osacompile")
				.arg("-o")
				.arg(path)
				.args(["-e", include_str!("viewer.applescript")]),
		)?;

		Ok(symlink(env::current_exe()?, path.join("Contents/Resources/ya"))?)
	}

	fn configure() -> Result<()> {
		let plist = Self::path().join("Contents/Info.plist");
		let types = r#"[{
		"CFBundleTypeRole": "Viewer",
		"LSItemContentTypes": ["public.folder", "public.item"],
		"LSHandlerRank": "Alternate"
	}]"#;
		let environment = json!({"YAZI_DESKTOP_PATH": env::var("PATH")?}).to_string();

		run_command(
			Command::new("/usr/bin/plutil")
				.args(["-replace", "CFBundleIdentifier", "-string", BUNDLE_ID])
				.arg(&plist),
		)?;
		run_command(
			Command::new("/usr/bin/plutil")
				.args(["-replace", "CFBundleDocumentTypes", "-json", types])
				.arg(&plist),
		)?;
		run_command(
			Command::new("/usr/bin/plutil")
				.args(["-insert", "LSEnvironment", "-json", &environment])
				.arg(&plist),
		)
	}

	fn register() -> Result<()> {
		let path = Self::path();
		run_command(Command::new("/usr/bin/codesign").args(["--force", "--sign", "-"]).arg(path))?;
		run_command(Command::new("/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister").arg("-f").arg(path))
	}
}

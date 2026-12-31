use std::{fs, path::{Path, PathBuf}, process::Command, sync::{LazyLock, mpsc}, time::Duration};

use anyhow::{Context, Result, ensure};
use block2::RcBlock;
use objc2::{msg_send, rc::{Retained, autoreleasepool}, runtime::{AnyClass, AnyObject, NSObjectProtocol}, sel};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSError, NSGlobalDomain, NSString, NSURL, NSUserDefaults, ns_string};
use serde::{Deserialize, Serialize};
use yazi_fs::{Xdg, ok_or_not_found};
use yazi_shim::OptionExt;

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

	pub(super) fn current() -> Result<Self> {
		autoreleasepool(|_| {
			let workspace = NSWorkspace::sharedWorkspace();
			ensure!(
				workspace.respondsToSelector(sel!(URLForApplicationToOpenContentType:)),
				"Desktop integration requires macOS 12 or newer"
			);

			let kind = Self::folder_type()?;
			let folder: Option<Retained<NSURL>> =
				unsafe { msg_send![&workspace, URLForApplicationToOpenContentType: &*kind] };

			let viewer = NSUserDefaults::standardUserDefaults()
				.persistentDomainForName(unsafe { NSGlobalDomain })
				.and_then(|prefs| prefs.objectForKey(ns_string!("NSFileViewer")))
				.map(|value| value.downcast::<NSString>().ok().context("Invalid NSFileViewer preference"))
				.transpose()?
				.map(|value| value.to_string())
				.non_empty();

			Ok(Self {
				viewer,
				folder: folder.and_then(|url| url.path()).map(|path| path.to_string().into()),
			})
		})
	}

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
			Self::set_folder(to.folder.as_deref())?;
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

	fn folder_type() -> Result<Retained<AnyObject>> {
		let class =
			AnyClass::get(c"UTType").context("Desktop integration requires macOS 12 or newer")?;
		let kind: Option<_> =
			unsafe { msg_send![class, typeWithIdentifier: ns_string!("public.folder")] };
		kind.context("Cannot find the folder content type")
	}

	fn set_folder(folder: Option<&Path>) -> Result<()> {
		autoreleasepool(|_| {
			let workspace = NSWorkspace::sharedWorkspace();
			let kind = Self::folder_type()?;
			let app = match folder.non_empty() {
				Some(path) => NSURL::from_directory_path(path).context("Invalid application path")?,
				None => workspace
					.URLForApplicationWithBundleIdentifier(ns_string!("com.apple.finder"))
					.context("Cannot find Finder")?,
			};

			let (tx, rx) = mpsc::channel();
			let callback = RcBlock::new(move |error: Option<&NSError>| {
				let _ = tx.send(autoreleasepool(|_| error.map_or(Ok(()), |e| Err(e.to_string()))));
			});
			let () = unsafe {
				msg_send![&workspace, setDefaultApplicationAtURL: &*app, toOpenContentType: &*kind, completionHandler: &*callback]
			};

			rx.recv_timeout(Duration::from_secs(60))
				.context("Timed out changing the folder handler")?
				.map_err(anyhow::Error::msg)
		})
	}
}

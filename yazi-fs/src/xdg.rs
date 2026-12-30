use std::{env, path::PathBuf, sync::LazyLock};

use yazi_shim::Uzers;

pub struct Xdg;

impl Xdg {
	pub(super) fn load() {
		Self::config_dir();
		Self::asset_dir();
		Self::state_dir();
		Self::runtime_dir();
		Self::temp_dir();
	}

	pub fn config_home() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			let path = if cfg!(any(target_os = "macos", target_os = "ios")) {
				Xdg::absolute_env("XDG_CONFIG_HOME").or_else(|| dirs::home_dir().map(|h| h.join(".config")))
			} else {
				dirs::config_dir()
			};
			path.expect("Failed to get config directory")
		});
		&DIR
	}

	pub fn config_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			if let Some(p) = Xdg::absolute_env("YAZI_CONFIG_HOME") {
				return p;
			}

			Xdg::config_home().join(if cfg!(windows) { "yazi\\config" } else { "yazi" })
		});
		&DIR
	}

	pub fn asset_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			let path = if cfg!(windows) {
				dirs::cache_dir().map(|p| p.join("yazi"))
			} else {
				Xdg::absolute_env("XDG_CACHE_HOME")
					.map(|p| p.join("yazi"))
					.or_else(|| dirs::home_dir().map(|h| h.join(".cache/yazi")))
			};
			path.expect("Failed to get asset directory")
		});
		&DIR
	}

	pub fn data_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> =
			LazyLock::new(|| dirs::data_dir().expect("Failed to get data directory"));
		&DIR
	}

	pub fn state_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			if cfg!(windows) {
				Xdg::data_dir().join("yazi\\state")
			} else {
				Xdg::absolute_env("XDG_STATE_HOME")
					.map(|p| p.join("yazi"))
					.or_else(|| dirs::home_dir().map(|h| h.join(".local/state/yazi")))
					.expect("Failed to get state directory")
			}
		});
		&DIR
	}

	pub fn runtime_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			let mut p = Xdg::absolute_env("XDG_RUNTIME_DIR").unwrap_or_else(env::temp_dir);

			p.push(format!("yazi+{}", Uzers::uid_or_zero()));
			p
		});
		&DIR
	}

	pub fn temp_dir() -> &'static PathBuf {
		static DIR: LazyLock<PathBuf> = LazyLock::new(|| {
			let mut p = env::temp_dir();
			assert!(p.is_absolute(), "Temporary directory path is not absolute");

			p.push(format!("yazi-{}", Uzers::uid_or_zero()));
			p
		});
		&DIR
	}

	fn absolute_env(name: &str) -> Option<PathBuf> {
		env::var_os(name).map(PathBuf::from).filter(|p| p.is_absolute())
	}
}

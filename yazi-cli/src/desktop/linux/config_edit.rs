use std::{fs, io::{self, Write}, path::{Path, PathBuf}};

use anyhow::{Context, Result};
use yazi_fs::{engine::Successor, ok_or_not_found};
use yazi_shim::OptionExt;

use super::ConfigKey;

pub(super) struct ConfigEdit {
	path: PathBuf,
	key:  ConfigKey<'static>,
}

impl ConfigEdit {
	pub(super) fn new(path: PathBuf, key: ConfigKey<'static>) -> Self { Self { path, key } }

	pub(super) fn backup(&self, previous: &mut Option<String>) -> Result<()> {
		let text = Self::read(&self.path)?.unwrap_or_default();
		let value = self.key.get(&text);
		if value != Some(self.key.value) {
			*previous = value.owned();
		}
		Ok(())
	}

	pub(super) fn apply(&self) -> Result<()> {
		Self::write(&self.path, &self.key.set(Self::read(&self.path)?.unwrap_or_default()))
	}

	pub(super) fn restore(&self, previous: Option<&str>) -> Result<()> {
		let Some(text) = Self::read(&self.path)? else { return Ok(()) };
		let Some(text) = self.key.restore(text, previous) else { return Ok(()) };
		Self::write(&self.path, &text)
	}

	pub(super) fn is_applied(&self) -> Result<bool> {
		Ok(self.key.matches(&Self::read(&self.path)?.unwrap_or_default()))
	}

	pub(super) fn read(path: &Path) -> io::Result<Option<String>> {
		ok_or_not_found(fs::read_to_string(path).map(Some))
	}

	pub(super) fn write(path: &Path, data: &str) -> Result<()> {
		let dir = path.parent().context("Invalid configuration path")?;
		fs::create_dir_all(dir)?;

		let mut file = Successor::new(path)?;
		file.write_all(data.as_bytes())?;
		file.replace(path)?;

		Ok(())
	}
}

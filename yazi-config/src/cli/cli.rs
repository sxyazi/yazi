use std::{fs, io::Write, path::PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use yazi_codegen::{DeserializeOver, DeserializeOver1};
use yazi_fs::{Xdg, engine::Successor, ok_or_not_found};
use yazi_shim::toml::DeserializeOver;

use super::Desktop;
use crate::Preset;

#[derive(Deserialize, DeserializeOver, DeserializeOver1, Serialize)]
pub struct Cli {
	pub desktop: Desktop,
}

impl Cli {
	fn path() -> PathBuf { Xdg::config_dir().join("cli.toml") }

	fn read() -> Result<String> {
		let p = Self::path();
		ok_or_not_found(fs::read_to_string(&p)).with_context(|| format!("Failed to read config {p:?}"))
	}

	pub fn load() -> Result<Self> {
		crate::parse("cli.toml", Preset::cli()?.deserialize_over(&Self::read()?))
	}

	pub fn save(&self) -> Result<()> {
		let data = toml::to_string(self)?;
		let path = Self::path();

		fs::create_dir_all(Xdg::config_dir())?;

		let mut file = Successor::new(&path)?;
		file.write_all(data.as_bytes())?;
		file.replace(path)?;
		Ok(())
	}
}

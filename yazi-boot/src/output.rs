use std::path::{Path, PathBuf};

use clap::builder::{OsStringValueParser, TypedValueParser};
use mlua::{IntoLua, Lua, Value};
use yazi_shared::{path::PathBufDyn, strand::Strand};
use yazi_shim::{OsStrExt2, path::OsPathExt};

#[derive(Clone, Debug, strum::EnumIs, strum::IntoStaticStr)]
#[strum(serialize_all = "snake_case", const_into_str)]
pub enum Output {
	Legacy(PathBuf),
	Path(PathBuf),
	Url(PathBuf),
}

impl Output {
	pub(crate) fn parser() -> impl TypedValueParser<Value = Self> {
		OsStringValueParser::new().try_map(|s| -> Result<_, &'static str> {
			let output = if let Some(path) = s.strip_ascii_prefix("url:") {
				Self::Url(path.into())
			} else if let Some(path) = s.strip_ascii_prefix("path:") {
				Self::Path(path.into())
			} else {
				Self::Legacy(s.into())
			};

			output.path().non_empty().ok_or("Missing output file")?;
			Ok(output)
		})
	}

	pub fn path(&self) -> &Path {
		match self {
			Self::Legacy(p) | Self::Path(p) | Self::Url(p) => p,
		}
	}

	pub fn into_path(self) -> PathBuf {
		match self {
			Self::Legacy(p) | Self::Path(p) | Self::Url(p) => p,
		}
	}

	pub fn separator(&self) -> Strand<'static> {
		if self.is_legacy() { "\n".into() } else { "\0".into() }
	}
}

impl IntoLua for Output {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		let format = self.into_str();
		let path = self.into_path();

		lua
			.create_table_from([
				("path", PathBufDyn::from(path).into_lua(lua)?),
				("format", format.into_lua(lua)?),
			])?
			.into_lua(lua)
	}
}

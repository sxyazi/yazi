use std::path::PathBuf;

use clap::builder::{OsStringValueParser, TypedValueParser};
use mlua::{IntoLua, Lua, Value};
use yazi_shared::path::PathBufDyn;
use yazi_shim::{OptionExt, OsStrExt2, path::OsPathExt};

#[derive(Clone, Debug)]
pub struct Output {
	pub path: PathBuf,
	pub url:  bool,
}

impl Output {
	pub(crate) fn parser() -> impl TypedValueParser<Value = Self> {
		OsStringValueParser::new().try_map(|s| -> Result<_, &'static str> {
			let url = s.strip_ascii_prefix("url:");
			let path = url.or_else(|| s.strip_ascii_prefix("path:")).owned();
			let output = Self { url: url.is_some(), path: path.unwrap_or(s).into() };

			output.path.non_empty().ok_or("Missing output file")?;
			Ok(output)
		})
	}
}

impl IntoLua for Output {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua
			.create_table_from([
				("path", PathBufDyn::from(self.path).into_lua(lua)?),
				("format", if self.url { "url" } else { "path" }.into_lua(lua)?),
			])?
			.into_lua(lua)
	}
}

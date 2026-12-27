use mlua::{FromLua, IntoLua, Lua, Table, Value};
use yazi_shared::url::UrlBuf;

#[derive(Clone, Debug)]
pub struct Reroute {
	pub url:    UrlBuf,
	pub reveal: bool,
}

impl FromLua for Reroute {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let t = Table::from_lua(value, lua)?;
		Ok(Self { url: t.raw_get("url")?, reveal: t.raw_get("reveal")? })
	}
}

impl IntoLua for Reroute {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua
			.create_table_from([
				("url", self.url.into_lua(lua)?),
				("reveal", self.reveal.into_lua(lua)?),
			])?
			.into_lua(lua)
	}
}

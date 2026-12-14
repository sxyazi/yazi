use mlua::{FromLua, IntoLua, Lua, LuaSerdeExt, Table, Value};
use serde::{Deserialize, Serialize};
use yazi_fs::sorter::SortOptions;
use yazi_shared::url::UrlBuf;
use yazi_shim::mlua::SER_OPT;

#[derive(Debug, Deserialize, Serialize)]
pub struct SortDirForm {
	pub url:  UrlBuf,
	#[serde(flatten)]
	pub opts: SortOptions,
}

impl From<UrlBuf> for SortDirForm {
	fn from(url: UrlBuf) -> Self { Self { url, opts: Default::default() } }
}

impl FromLua for SortDirForm {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let t = Table::from_lua(value, lua)?;

		let url = t.raw_get("url")?;
		t.raw_remove("url")?;

		Ok(Self { url, opts: lua.from_value(Value::Table(t))? })
	}
}

impl IntoLua for SortDirForm {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		let t = Table::from_lua(lua.to_value_with(&self.opts, SER_OPT)?, lua)?;
		t.raw_set("url", self.url)?;
		t.into_lua(lua)
	}
}

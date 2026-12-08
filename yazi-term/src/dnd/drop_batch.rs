use mlua::{IntoLuaMulti, Lua, MultiValue};
use strum::IntoStaticStr;
use yazi_shim::strum::IntoStr;

#[derive(IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum DropBatch {
	File(Vec<u8>),
	Link(Vec<u8>),
	LinkFile(Vec<u8>),
	LinkDir(Vec<u8>),
}

impl DropBatch {
	fn into_data(self) -> Vec<u8> {
		match self {
			Self::File(data) | Self::Link(data) | Self::LinkFile(data) | Self::LinkDir(data) => data,
		}
	}
}

impl IntoLuaMulti for DropBatch {
	fn into_lua_multi(self, lua: &Lua) -> mlua::Result<MultiValue> {
		let kind = (&self).into_str();
		let data = lua.create_external_string(self.into_data())?;

		(kind, data).into_lua_multi(lua)
	}
}

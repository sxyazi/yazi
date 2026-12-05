use mlua::{IntoLuaMulti, Lua, MultiValue};

pub enum DropBatch {
	File(Vec<u8>),
	Link(Vec<u8>),
}

impl IntoLuaMulti for DropBatch {
	fn into_lua_multi(self, lua: &Lua) -> mlua::Result<MultiValue> {
		let (kind, data) = match self {
			Self::File(data) => ("file", data),
			Self::Link(target) => ("link", target),
		};

		(kind, lua.create_external_string(data)?).into_lua_multi(lua)
	}
}

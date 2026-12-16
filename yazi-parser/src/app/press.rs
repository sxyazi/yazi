use mlua::{FromLua, IntoLua, Lua, LuaSerdeExt, Value};
use serde::{Deserialize, Serialize};
use yazi_shim::mlua::SER_OPT;
use yazi_term::event::KeyEvent;

#[derive(Debug, Deserialize, Serialize)]
pub struct PressForm {
	pub key: KeyEvent,
}

impl From<KeyEvent> for PressForm {
	fn from(key: KeyEvent) -> Self { Self { key } }
}

impl FromLua for PressForm {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> { lua.from_value(value) }
}

impl IntoLua for PressForm {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { lua.to_value_with(&self, SER_OPT) }
}

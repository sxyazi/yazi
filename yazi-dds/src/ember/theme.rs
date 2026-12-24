use mlua::{IntoLua, Lua, Value};
use serde::{Deserialize, Serialize};

use super::Ember;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberTheme {}

impl EmberTheme {
	pub(crate) fn borrowed() -> Ember<'static> { Self {}.into() }

	pub(crate) fn owned() -> Ember<'static> { Self::borrowed() }
}

impl From<EmberTheme> for Ember<'_> {
	fn from(value: EmberTheme) -> Self { Self::Theme(value) }
}

impl IntoLua for EmberTheme {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { lua.create_table()?.into_lua(lua) }
}

use anyhow::anyhow;
use mlua::{ExternalError, FromLua, IntoLua, Lua, Value};
use yazi_dds::ember::EmberInputs;
use yazi_shared::event::{ActionCow, FromAction};

#[derive(Debug)]
pub struct UpdateHistoryForm(pub EmberInputs<'static>);

impl<C> FromAction<C> for UpdateHistoryForm {
	fn from_action(mut a: ActionCow, _: &C) -> anyhow::Result<Self> {
		a.take_any(0).map(Self).ok_or_else(|| anyhow!("Invalid payload in UpdateHistoryForm"))
	}
}

impl FromLua for UpdateHistoryForm {
	fn from_lua(_: Value, _: &Lua) -> mlua::Result<Self> { Err("unsupported".into_lua_err()) }
}

impl IntoLua for UpdateHistoryForm {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { self.0.into_lua(lua) }
}

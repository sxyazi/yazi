use mlua::{ExternalError, IntoLua, Lua, Value};
use yazi_core::mgr::FindOpt;
use yazi_shared::event::{ActionCow, FromAction};

#[derive(Debug)]
pub struct FindForm {
	pub opt: FindOpt,
}

impl From<FindOpt> for FindForm {
	fn from(opt: FindOpt) -> Self { Self { opt } }
}

impl<C> FromAction<C> for FindForm {
	fn from_action(mut a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self { opt: if let Some(opt) = a.take_any("opt") { opt } else { a.deserialize()? } })
	}
}

impl IntoLua for FindForm {
	fn into_lua(self, _: &Lua) -> mlua::Result<Value> { Err("unsupported".into_lua_err()) }
}

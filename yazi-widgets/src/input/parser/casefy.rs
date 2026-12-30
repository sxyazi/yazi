use mlua::{ExternalError, FromLua, IntoLua, Lua, Value};
use yazi_shared::event::{ActionCow, FromAction};

#[derive(Debug)]
pub struct CasefyOpt {
	upper: bool,
}

impl<C> FromAction<C> for CasefyOpt {
	fn from_action(a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self { upper: a.str(0) == "upper" })
	}
}

impl FromLua for CasefyOpt {
	fn from_lua(_: Value, _: &Lua) -> mlua::Result<Self> { Err("unsupported".into_lua_err()) }
}

impl IntoLua for CasefyOpt {
	fn into_lua(self, _: &Lua) -> mlua::Result<Value> { Err("unsupported".into_lua_err()) }
}

impl CasefyOpt {
	pub(crate) fn transform(&self, s: &mut str) {
		if self.upper { s.make_ascii_uppercase() } else { s.make_ascii_lowercase() }
	}
}

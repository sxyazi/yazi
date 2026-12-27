use mlua::{ExternalError, IntoLua, Lua, Value};
use yazi_shared::{event::{ActionCow, FromAction}, url::UrlBuf};

#[derive(Debug, Default)]
pub struct SpotOpt {
	pub targets: Vec<UrlBuf>,
	pub skip:    Option<usize>,
	pub force:   bool,
}

impl<C> FromAction<C> for SpotOpt {
	fn from_action(mut a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self { targets: a.take_seq(), skip: a.get("skip").ok(), force: a.bool("force") })
	}
}

impl IntoLua for SpotOpt {
	fn into_lua(self, _: &Lua) -> mlua::Result<Value> { Err("unsupported".into_lua_err()) }
}

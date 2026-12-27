use mlua::{ExternalError, IntoLua, Lua, Value};
use yazi_fs::files::Files;
use yazi_shared::event::{ActionCow, FromAction};

#[derive(Debug, Default)]
pub struct SpotDoForm {
	pub files: Files,
	pub skip:  Option<usize>,
	pub force: bool,
}

impl From<usize> for SpotDoForm {
	fn from(skip: usize) -> Self { Self { skip: Some(skip), ..Default::default() } }
}

impl From<bool> for SpotDoForm {
	fn from(force: bool) -> Self { Self { force, ..Default::default() } }
}

impl<C> FromAction<C> for SpotDoForm {
	fn from_action(mut a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self {
			files: a.take_any("files").unwrap_or_default(),
			skip:  a.get("skip").ok(),
			force: a.bool("force"),
		})
	}
}

impl IntoLua for SpotDoForm {
	fn into_lua(self, _: &Lua) -> mlua::Result<Value> { Err("unsupported".into_lua_err()) }
}

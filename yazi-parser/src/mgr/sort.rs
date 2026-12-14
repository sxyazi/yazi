use std::ops::Deref;

use mlua::{FromLua, IntoLua, Lua, LuaSerdeExt, Value};
use serde::{Deserialize, Serialize};
use yazi_core::{Ctx, tab::Folder};
use yazi_fs::sorter::SortOptions;
use yazi_shared::{data::Data, event::{ActionCow, FromAction}};
use yazi_shim::mlua::SER_OPT;

#[derive(Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct SortForm {
	#[serde(default)]
	pub r#for: SortFormFor,
	#[serde(flatten)]
	pub opts:  SortOptions,
}

impl Deref for SortForm {
	type Target = SortOptions;

	fn deref(&self) -> &Self::Target { &self.opts }
}

impl<C> FromAction<C> for SortForm {
	fn from_action(a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self { r#for: a.opt("for")?.unwrap_or_default(), opts: a.deserialize()? })
	}
}

impl FromLua for SortForm {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> { lua.from_value(value) }
}

impl IntoLua for SortForm {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { lua.to_value_with(&self, SER_OPT) }
}

// --- For
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortFormFor {
	#[default]
	Tab,
	Parent,
	Current,
	Preview,
}

impl TryFrom<&Data> for SortFormFor {
	type Error = serde::de::value::Error;

	fn try_from(value: &Data) -> Result<Self, Self::Error> { Self::deserialize(value) }
}

impl SortFormFor {
	pub fn folder_mut<'a>(self, cx: &'a mut Ctx) -> Option<&'a mut Folder> {
		match self {
			Self::Tab => None,
			Self::Current => Some(cx.current_mut()),
			Self::Parent => cx.parent_mut(),
			Self::Preview => cx.hovered_folder_mut(),
		}
	}
}

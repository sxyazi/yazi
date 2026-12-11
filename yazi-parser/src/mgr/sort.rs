use mlua::{FromLua, IntoLua, Lua, LuaSerdeExt, Value};
use serde::{Deserialize, Serialize};
use yazi_fs::{FilesSorter, SortBy, SortFallback};
use yazi_shared::event::{ActionCow, FromAction};
use yazi_shim::mlua::SER_OPT;

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct SortForm {
	#[serde(alias = "0")]
	pub by:        Option<SortBy>,
	#[serde(default)]
	pub r#for:     SortFormFor,
	pub reverse:   Option<bool>,
	#[serde(alias = "dir-first")]
	pub dir_first: Option<bool>,
	pub sensitive: Option<bool>,
	pub translit:  Option<bool>,
	pub fallback:  Option<SortFallback>,
}

impl<C> FromAction<C> for SortForm {
	fn from_action(a: ActionCow, _: &C) -> anyhow::Result<Self> { Ok(a.deserialize()?) }
}

impl SortForm {
	pub fn apply(&self, sorter: FilesSorter) -> FilesSorter {
		FilesSorter {
			by:        self.by.unwrap_or(sorter.by),
			sensitive: self.sensitive.unwrap_or(sorter.sensitive),
			reverse:   self.reverse.unwrap_or(sorter.reverse),
			dir_first: self.dir_first.unwrap_or(sorter.dir_first),
			translit:  self.translit.unwrap_or(sorter.translit),
			fallback:  self.fallback.unwrap_or(sorter.fallback),
		}
	}
}

impl FromLua for SortForm {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> { lua.from_value(value) }
}

impl IntoLua for SortForm {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { lua.to_value_with(&self, SER_OPT) }
}

// --- For
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SortFormFor {
	#[default]
	Tab,
	Parent,
	Current,
	Preview,
}

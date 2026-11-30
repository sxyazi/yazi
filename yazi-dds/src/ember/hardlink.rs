use std::borrow::Cow;

use mlua::{IntoLua, Lua, Value};
use serde::{Deserialize, Serialize};
use yazi_shared::url::UrlBuf;

use super::Ember;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberHardlink<'a> {
	items: Cow<'a, [EmberHardlinkItem]>,
}

impl<'a> EmberHardlink<'a> {
	pub(crate) fn borrowed(items: &'a [EmberHardlinkItem]) -> Ember<'a> {
		Self { items: Cow::Borrowed(items) }.into()
	}
}

impl EmberHardlink<'static> {
	pub(crate) fn owned(items: Vec<EmberHardlinkItem>) -> Ember<'static> {
		Self { items: Cow::Owned(items) }.into()
	}
}

impl<'a> From<EmberHardlink<'a>> for Ember<'a> {
	fn from(value: EmberHardlink<'a>) -> Self { Self::Hardlink(value) }
}

impl IntoLua for EmberHardlink<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua.create_table_from([("items", self.items.into_owned())])?.into_lua(lua)
	}
}

// --- Item
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberHardlinkItem {
	pub(crate) original: UrlBuf,
	pub(crate) link:     UrlBuf,
}

impl IntoLua for EmberHardlinkItem {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua.create_table_from([("original", self.original), ("link", self.link)])?.into_lua(lua)
	}
}

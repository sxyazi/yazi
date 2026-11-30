use std::borrow::Cow;

use mlua::{IntoLua, Lua, Value};
use serde::{Deserialize, Serialize};
use yazi_shared::{path::PathBufDyn, url::UrlBuf};

use super::Ember;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberSymlink<'a> {
	items: Cow<'a, [EmberSymlinkItem]>,
}

impl<'a> EmberSymlink<'a> {
	pub(crate) fn borrowed(items: &'a [EmberSymlinkItem]) -> Ember<'a> {
		Self { items: Cow::Borrowed(items) }.into()
	}
}

impl EmberSymlink<'static> {
	pub(crate) fn owned(items: Vec<EmberSymlinkItem>) -> Ember<'static> {
		Self { items: Cow::Owned(items) }.into()
	}
}

impl<'a> From<EmberSymlink<'a>> for Ember<'a> {
	fn from(value: EmberSymlink<'a>) -> Self { Self::Symlink(value) }
}

impl IntoLua for EmberSymlink<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua.create_table_from([("items", self.items.into_owned())])?.into_lua(lua)
	}
}

// --- Item
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberSymlinkItem {
	pub(crate) link:   UrlBuf,
	pub(crate) target: PathBufDyn,
}

impl IntoLua for EmberSymlinkItem {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua
			.create_table_from([
				("link", self.link.into_lua(lua)?),
				("target", self.target.into_lua(lua)?),
			])?
			.into_lua(lua)
	}
}

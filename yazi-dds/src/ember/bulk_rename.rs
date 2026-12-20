use hashbrown::HashMap;
use mlua::{IntoLua, Lua, Value};
use serde::{Deserialize, Serialize};
use yazi_shared::url::{AsUrl, UrlCow};

use super::Ember;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberBulkRename<'a> {
	changes: HashMap<UrlCow<'a>, UrlCow<'a>>,
}

impl<'a> EmberBulkRename<'a> {
	pub(crate) fn borrowed<I, F, T>(changes: I) -> Ember<'a>
	where
		I: Iterator<Item = (&'a F, &'a T)>,
		F: AsUrl + 'a,
		T: AsUrl + 'a,
	{
		Self { changes: changes.map(|(from, to)| (from.into(), to.into())).collect() }.into()
	}
}

impl EmberBulkRename<'static> {
	pub(crate) fn owned<'a, I, F, T>(changes: I) -> Ember<'static>
	where
		I: Iterator<Item = (&'a F, &'a T)>,
		F: AsUrl + 'a,
		T: AsUrl + 'a,
	{
		Self {
			changes: changes.map(|(from, to)| (from.as_url().to_cow(), to.as_url().to_cow())).collect(),
		}
		.into()
	}
}

impl<'a> From<EmberBulkRename<'a>> for Ember<'a> {
	fn from(value: EmberBulkRename<'a>) -> Self { Self::BulkRename(value) }
}

impl IntoLua for EmberBulkRename<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua
			.create_table_from(
				self.changes.into_iter().map(|(from, to)| (from.into_owned(), to.into_owned())),
			)?
			.into_lua(lua)
	}
}

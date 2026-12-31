use std::{ops::{Deref, DerefMut}, sync::Arc};

use mlua::{FromLua, Lua, LuaSerdeExt, UserData, UserDataFields, Value};
use serde::Deserialize;
use yazi_shared::event::Cmd;
use yazi_shim::mlua::CacheableFields;

use crate::{Mixable, Selectable, plugin::Spotter};

#[derive(Clone, Debug, Deserialize)]
pub struct SpotterArc(Arc<Spotter>);

impl Deref for SpotterArc {
	type Target = Arc<Spotter>;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl DerefMut for SpotterArc {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}

impl From<Spotter> for SpotterArc {
	fn from(value: Spotter) -> Self { Self(value.into()) }
}

impl SpotterArc {
	pub fn same_arc(&self, other: &Self) -> bool { Arc::ptr_eq(&self.0, &other.0) }
}

impl Mixable for SpotterArc {
	fn any_file(&self) -> bool { self.0.any_file() }

	fn any_dir(&self) -> bool { self.0.any_dir() }
}

impl FromLua for SpotterArc {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> { lua.from_value(value) }
}

impl UserData for SpotterArc {
	fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
		let mut fields = CacheableFields::new(fields);

		fields.add_field_method_get("id", |_, me| Ok(me.id));

		fields.add_cached_field("run", |_, me| Ok(Cmd::clone(me)));
		fields.add_cached_field("url", |_, me| Ok(me.url_pat().cloned()));
		fields.add_cached_field("mime", |_, me| Ok(me.mime_pat().cloned()));
	}
}

use std::{borrow::Cow, ops::Deref};

use hashbrown::HashMap;
use mlua::{AnyUserData, FromLua, IntoLua, IntoLuaMulti, Lua, MetaMethod, UserData, UserDataMethods, Value};
use serde::{Deserialize, Serialize};
use yazi_macro::impl_data_any;

use super::Ember;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct EmberInputs<'a>(pub Cow<'a, HashMap<String, Vec<String>>>);

impl_data_any!(EmberInputs<'static>, from_into_lua = inherit);

impl Deref for EmberInputs<'_> {
	type Target = HashMap<String, Vec<String>>;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl From<EmberInputs<'_>> for HashMap<String, Vec<String>> {
	fn from(EmberInputs(inputs): EmberInputs<'_>) -> Self { inputs.into_owned() }
}

impl<'a> EmberInputs<'a> {
	pub(crate) fn borrowed(inputs: &'a HashMap<String, Vec<String>>) -> Ember<'a> {
		Ember::Inputs(Self(Cow::Borrowed(inputs)))
	}

	pub(crate) fn owned(inputs: &HashMap<String, Vec<String>>) -> Ember<'a> {
		Ember::Inputs(Self(Cow::Owned(inputs.clone())))
	}
}

impl FromLua for EmberInputs<'static> {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let EmberInputGroups(entries) = AnyUserData::from_lua(value, lua)?.take()?;
		Ok(Self(Cow::Owned(entries)))
	}
}

impl IntoLua for EmberInputs<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		EmberInputGroups(self.into()).into_lua(lua)
	}
}

// --- EmberInputGroups
struct EmberInputGroups(HashMap<String, Vec<String>>);

impl UserData for EmberInputGroups {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		methods.add_meta_function(MetaMethod::Pairs, |lua, ud: AnyUserData| {
			let mut keys = ud.borrow::<Self>()?.0.keys().cloned().collect::<Vec<_>>().into_iter();

			lua.create_function_mut(move |lua, ()| {
				let Some(key) = keys.next() else { return ().into_lua_multi(lua) };
				let me = ud.borrow::<Self>()?;
				let entries = lua.create_sequence_from(me.0[&key].iter().map(String::as_str))?;

				(key, entries).into_lua_multi(lua)
			})
		});
	}
}

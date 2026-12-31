use std::marker::PhantomData;

use mlua::{ExternalError, FromLua, Lua, Table, Value};
use serde::de::{DeserializeOwned, value::MapAccessDeserializer};

use crate::{mlua::{SequenceIter, TableAccess}, toml::DeserializeOverWith};

// --- DeserializeOverLua
pub trait DeserializeOverLua: DeserializeOverWith {
	fn deserialize_over_lua(self, table: &Table) -> mlua::Result<Self> {
		let de = mlua::serde::Deserializer::new(Value::Table(table.clone()));
		self.deserialize_over_with(de).map_err(|e| e.into_lua_err())
	}
}

impl<T: DeserializeOverWith> DeserializeOverLua for T {}

// --- LuaTableExt
pub trait LuaTableExt {
	/// Deserializes fields, mapping positive integer keys to zero-based Serde field names.
	/// Nested values retain mlua's normal deserialization semantics.
	fn deserialize<T: DeserializeOwned>(&self) -> mlua::Result<T>;

	fn sequence_iter<V: FromLua>(&self, lua: &Lua) -> SequenceIter<V>;
}

impl LuaTableExt for Table {
	fn deserialize<T: DeserializeOwned>(&self) -> mlua::Result<T> {
		T::deserialize(MapAccessDeserializer::new(TableAccess::from(self)))
	}

	fn sequence_iter<V: FromLua>(&self, lua: &Lua) -> SequenceIter<V> {
		SequenceIter {
			lua:      lua.clone(),
			table:    self.clone(),
			index:    0,
			_phantom: PhantomData,
		}
	}
}

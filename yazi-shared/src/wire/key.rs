use std::borrow::Cow;

use mlua::{ExternalError, FromLua, IntoLua, Lua, Value};
use serde::{Deserialize, de::{self, IntoDeserializer}};
use strum::EnumIs;

use super::Wire;

#[derive(Clone, Debug, Deserialize, EnumIs, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[serde(untagged)]
pub enum WireKey<'a> {
	Integer(i64),
	String(Cow<'a, str>),
}

impl From<i64> for WireKey<'_> {
	fn from(value: i64) -> Self { Self::Integer(value) }
}

impl<'a> From<&'a str> for WireKey<'a> {
	fn from(value: &'a str) -> Self { Self::String(Cow::Borrowed(value)) }
}

impl From<String> for WireKey<'_> {
	fn from(value: String) -> Self { Self::String(Cow::Owned(value)) }
}

impl From<WireKey<'_>> for Wire {
	fn from(value: WireKey<'_>) -> Self {
		match value {
			WireKey::Integer(i) => Self::Integer(i),
			WireKey::String(s) => Self::String(s.into_owned()),
		}
	}
}

impl<'de> IntoDeserializer<'de, de::value::Error> for WireKey<'_> {
	type Deserializer = Wire;

	fn into_deserializer(self) -> Self::Deserializer { self.into() }
}

impl FromLua for WireKey<'_> {
	fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
		match value {
			Value::Integer(i) => Ok(i.into()),
			Value::String(s) => Ok(s.to_str()?.to_owned().into()),
			_ => Err("unsupported value in wire data".into_lua_err()),
		}
	}
}

impl IntoLua for WireKey<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		Ok(match self {
			Self::Integer(i) => Value::Integer(i),
			Self::String(s) => Value::String(lua.create_external_string(s.into_owned())?),
		})
	}
}

impl IntoLua for &WireKey<'_> {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		Ok(match self {
			WireKey::Integer(i) => Value::Integer(*i),
			WireKey::String(s) => Value::String(lua.create_string(s.as_bytes())?),
		})
	}
}

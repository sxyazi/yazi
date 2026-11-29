use std::io::{self, ErrorKind};

use mlua::{FromLua, Lua, Value};
use strum::EnumIs;

#[derive(Clone, Copy, Debug, Default, EnumIs, Eq, PartialEq)]
pub enum Sameness {
	Same,
	Different,
	#[default]
	Unknown,
}

impl From<bool> for Sameness {
	fn from(same: bool) -> Self { if same { Self::Same } else { Self::Different } }
}

impl TryFrom<Sameness> for bool {
	type Error = io::Error;

	fn try_from(value: Sameness) -> io::Result<Self> {
		match value {
			Sameness::Same => Ok(true),
			Sameness::Different => Ok(false),
			Sameness::Unknown => Err(io::Error::new(ErrorKind::Unsupported, "Cannot determine identity")),
		}
	}
}

impl FromLua for Sameness {
	fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
		match value {
			Value::Nil => Ok(Self::Unknown),
			Value::Boolean(same) => Ok(same.into()),
			value => Err(mlua::Error::FromLuaConversionError {
				from:    value.type_name(),
				to:      "Sameness".into(),
				message: Some("expected true, false, or nil".into()),
			}),
		}
	}
}

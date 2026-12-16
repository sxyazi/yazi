use std::ops::{Deref, DerefMut};

use mlua::{AnyUserData, ExternalError, FromLua, IntoLua, Lua, MetaMethod, Table, UserData, UserDataMethods, Value};
use unicode_width::UnicodeWidthChar;

const EXPECTED: &str = "expected a string or Span";

pub struct Span(pub(super) ratatui_core::text::Span<'static>);

impl Deref for Span {
	type Target = ratatui_core::text::Span<'static>;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl DerefMut for Span {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
}

impl Span {
	pub fn compose(lua: &Lua) -> mlua::Result<Value> {
		let new = lua.create_function(|_, (_, span): (Table, Self)| Ok(span))?;

		let span = lua.create_table()?;
		span.set_metatable(Some(lua.create_table_from([(MetaMethod::Call.name(), new)])?))?;

		span.into_lua(lua)
	}
}

impl TryFrom<&AnyUserData> for Span {
	type Error = mlua::Error;

	fn try_from(value: &AnyUserData) -> Result<Self, Self::Error> {
		if let Ok(span) = value.take() { Ok(span) } else { Err(EXPECTED.into_lua_err()) }
	}
}

impl FromLua for Span {
	fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
		Ok(match value {
			Value::String(s) => Self(s.to_string_lossy().into()),
			Value::UserData(ud) => Self::try_from(&ud)?,
			_ => Err(EXPECTED.into_lua_err())?,
		})
	}
}

impl UserData for Span {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		crate::impl_style_method!(methods, 0.style);
		crate::impl_style_shorthands!(methods, 0.style);

		methods.add_method("visible", |_, Self(me), ()| {
			Ok(me.content.chars().any(|c| c.width().unwrap_or(0) > 0))
		});
	}
}

use std::{any::TypeId, mem, ops::{Deref, DerefMut}};

use ansi_to_tui::IntoText;
use mlua::{AnyUserData, BorrowedBytes, ExternalError, ExternalResult, FromLua, Function, IntoLua, Lua, MetaMethod, Table, UserData, UserDataMethods, Value};
use ratatui_core::widgets::Widget;
use unicode_width::UnicodeWidthChar;

use super::{Area, Span};
use crate::elements::{Align, Spatial};

const EXPECTED: &str = "expected a string, Span, Line, or a table of them";

#[derive(Clone, Debug, Default)]
pub struct Line {
	area: Area,

	pub(super) inner: ratatui_core::text::Line<'static>,
}

impl Deref for Line {
	type Target = ratatui_core::text::Line<'static>;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl DerefMut for Line {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.inner }
}

impl Line {
	pub fn compose(lua: &Lua) -> mlua::Result<Value> {
		let new = lua.create_function(|_, (_, line): (Table, Self)| Ok(line))?;

		let parse = lua.create_function(|_, code: BorrowedBytes| {
			let Some(line) = code.split_inclusive(|&b| b == b'\n').next() else {
				return Ok(Self::default());
			};

			let inner = line.into_text().into_lua_err()?.lines.into_iter().next().unwrap_or_default();
			Ok(Self { inner, ..Default::default() })
		})?;

		let line = lua.create_table_from([("parse", parse)])?;
		line.set_metatable(Some(lua.create_table_from([(MetaMethod::Call.name(), new)])?))?;
		line.into_lua(lua)
	}
}

impl From<ratatui_core::text::Line<'static>> for Line {
	fn from(value: ratatui_core::text::Line<'static>) -> Self {
		Self { inner: value, ..Default::default() }
	}
}

impl From<Span> for Line {
	fn from(value: Span) -> Self { Self { inner: value.0.into(), ..Default::default() } }
}

impl From<Line> for ratatui_core::text::Line<'static> {
	fn from(value: Line) -> Self { value.inner }
}

impl TryFrom<&AnyUserData> for Line {
	type Error = mlua::Error;

	fn try_from(value: &AnyUserData) -> Result<Self, Self::Error> {
		match value.type_id() {
			Some(t) if t == TypeId::of::<Self>() => value.take(),
			Some(t) if t == TypeId::of::<Span>() => Ok(value.take::<Span>()?.into()),
			_ => Err(EXPECTED.into_lua_err()),
		}
	}
}

impl TryFrom<Table> for Line {
	type Error = mlua::Error;

	fn try_from(tb: Table) -> Result<Self, Self::Error> {
		let mut spans = Vec::with_capacity(tb.raw_len());
		for v in tb.sequence_values() {
			match v? {
				Value::String(s) => spans.push(s.to_string_lossy().into()),
				Value::UserData(ud) => match ud.type_id() {
					Some(t) if t == TypeId::of::<Span>() => spans.push(ud.take::<Span>()?.0),
					Some(t) if t == TypeId::of::<Self>() => {
						let mut inner = ud.take::<Self>()?.inner;
						inner.spans.iter_mut().for_each(|s| s.style = inner.style.patch(s.style));
						spans.extend(inner.spans);
					}
					_ => Err(EXPECTED.into_lua_err())?,
				},
				_ => Err(EXPECTED.into_lua_err())?,
			}
		}
		Ok(Self { inner: spans.into(), ..Default::default() })
	}
}

impl Spatial for Line {
	fn area(&self) -> Area { self.area }

	fn set_area(&mut self, area: Area) { self.area = area; }
}

impl Widget for &Line {
	fn render(self, rect: ratatui_core::layout::Rect, buf: &mut ratatui_core::buffer::Buffer) {
		(&self.inner).render(rect, buf);
	}
}

impl FromLua for Line {
	fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
		Ok(match value {
			Value::Table(tb) => Self::try_from(tb)?,
			Value::String(s) => Self { inner: s.to_string_lossy().into(), ..Default::default() },
			Value::UserData(ud) => Self::try_from(&ud)?,
			_ => Err(EXPECTED.into_lua_err())?,
		})
	}
}

impl UserData for Line {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		crate::impl_area_method!(methods);
		crate::impl_style_method!(methods, style);
		crate::impl_style_shorthands!(methods, style);

		methods.add_method("width", |_, me, ()| Ok(me.width()));
		methods.add_function("align", |_, (ud, align): (AnyUserData, Align)| {
			ud.borrow_mut::<Self>()?.alignment = Some(align.0);
			Ok(ud)
		});
		methods.add_method("visible", |_, me, ()| {
			Ok(me.iter().flat_map(|s| s.content.chars()).any(|c| c.width().unwrap_or(0) > 0))
		});
		methods.add_function("map", |_, (ud, f): (AnyUserData, Function)| {
			let mut me = ud.borrow_mut::<Self>()?;
			for span in &mut me.spans {
				*span = f.call::<Span>(Span(mem::take(span)))?.0;
			}
			Ok(ud)
		});
	}
}

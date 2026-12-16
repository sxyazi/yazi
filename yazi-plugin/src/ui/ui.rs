use mlua::{Lua, Value};
use yazi_binding::{Composer, ComposerGet, elements::{Align, Bar, Border, Color, Constraint, Edge, Fill, Gauge, Layout, Line, List, Pad, Rect, Row, Span, Table, Text, Truncate, Wrap}, position::Position, style::Style};
use yazi_config::THEME;
use yazi_dds::Pubsub;
use yazi_macro::log_if_err;
use yazi_shim::strum::IntoStr;
use yazi_widgets::{clear::Clear, input::{InputArc, InputEvent}};

pub(crate) fn compose() -> Composer<ComposerGet> {
	fn get(lua: &Lua, key: &[u8]) -> mlua::Result<Value> {
		match key {
			// Elements
			b"Align" => Align::compose(lua),
			b"Bar" => Bar::compose(lua),
			b"Border" => Border::compose(lua),
			b"Clear" => Clear::compose(lua),
			b"Color" => Color::compose(lua),
			b"Constraint" => Constraint::compose(lua),
			b"Edge" => Edge::compose(lua),
			b"Fill" => Fill::compose(lua),
			b"Gauge" => Gauge::compose(lua),
			b"Input" => InputArc::compose(lua, (&THEME.input).into(), publish_input),
			b"Layout" => Layout::compose(lua),
			b"Line" => Line::compose(lua),
			b"List" => List::compose(lua),
			b"Pad" => Pad::compose(lua),
			b"Pos" => Position::compose(lua),
			b"Rect" => Rect::compose(lua),
			b"Row" => Row::compose(lua),
			b"Span" => Span::compose(lua),
			b"Style" => Style::compose(lua),
			b"Table" => Table::compose(lua),
			b"Text" => Text::compose(lua),
			b"Wrap" => Wrap::compose(lua),

			// Functions
			b"area" => super::area(lua),
			b"hide" => super::hide(lua),
			b"lines" => super::lines(lua),
			b"printable" => super::printable(lua),
			b"redraw" => super::redraw(lua),
			b"render" => super::render(lua),
			b"truncate" => Truncate::compose(lua),
			b"width" => super::width(lua),
			_ => Ok(Value::Nil),
		}
	}

	Composer::new(get)
}

fn publish_input(event: InputEvent) {
	log_if_err!(Pubsub::pub_after_input((&event).into_str(), event.value()));
}

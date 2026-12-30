use mlua::{ObjectLike, Table};
use ratatui_core::{buffer::Buffer, layout::Rect};
use yazi_core::Core;
use yazi_plugin::LUA;
use yazi_widgets::Renderables;

pub(super) struct Renderer<'a> {
	core:      &'a Core,
	component: &'a str,
	redrawer:  &'a str,
}

impl<'a> Renderer<'a> {
	pub(super) fn new(core: &'a Core, component: &'a str) -> Self {
		Self { core, component, redrawer: "redraw" }
	}

	pub(super) fn with_redrawer(mut self, redrawer: &'a str) -> Self {
		self.redrawer = redrawer;
		self
	}

	pub(super) fn render(self, area: Rect, buf: &mut Buffer) -> mlua::Result<()> {
		let area = yazi_binding::elements::Rect::from(area);

		let value = LUA
			.globals()
			.raw_get::<Table>(self.component)?
			.call_method::<Table>("new", area)?
			.call_method(self.redrawer, ())?;

		Renderables::reduce(value, |element| element.render_with(buf, |p| self.core.mgr.area(p)));

		Ok(())
	}
}

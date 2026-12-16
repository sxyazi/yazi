use anyhow::Result;
use ratatui_widgets::block::Padding;
use yazi_binding::position::Position;
use yazi_config::{KEYMAP, keymap::ChordArc};
use yazi_macro::render;
use yazi_shared::Layer;
use yazi_term::event::KeyEvent;
use yazi_tty::sequence::SetCursorStyle;
use yazi_widgets::{Scrollable, input::Input};

#[derive(Default)]
pub struct Help {
	pub visible:  bool,
	pub layer:    Layer,
	pub position: Position,
	pub bindings: Vec<ChordArc>,

	// Filter
	pub input:   Input,
	pub keyword: String,

	pub offset: usize,
	pub cursor: usize,
	pub height: u16,
}

impl Help {
	pub fn r#type(&mut self, key: &KeyEvent) -> Result<bool> {
		if self.visible && self.input.r#type(key)? {
			self.filter_apply();
			Ok(true)
		} else {
			Ok(false)
		}
	}

	pub fn filter_apply(&mut self) {
		let kw = self.input.value();

		if kw.is_empty() {
			self.keyword.clear();
			self.bindings = KEYMAP.chords(self.layer).to_vec();
		} else if self.keyword != kw {
			kw.clone_into(&mut self.keyword);
			self.bindings = Self::filter_chords(&KEYMAP.chords(self.layer), kw);
		}

		render!(self.scroll(0));
	}

	fn filter_chords(chords: &[ChordArc], kw: &str) -> Vec<ChordArc> {
		let lowercased = kw.to_lowercase();
		let mut exact = vec![];
		let mut icase = vec![];
		let mut contains = vec![];
		let mut desc = vec![];

		for c in chords {
			let on = c.on();
			if on.starts_with(kw) {
				exact.push(c.clone());
				continue;
			}

			let on = on.to_lowercase();
			if on.starts_with(&lowercased) {
				icase.push(c.clone());
			} else if on.contains(&lowercased) {
				contains.push(c.clone());
			} else if c.desc_or_run().to_lowercase().contains(&lowercased) {
				desc.push(c.clone());
			}
		}

		exact.extend(icase);
		exact.extend(contains);
		exact.extend(desc);
		exact
	}
}

impl Help {
	pub fn padding(&self) -> Padding { Padding::new(1, 1, 1, 1) }

	// --- Bindings
	pub fn window(&self) -> &[ChordArc] {
		let end = (self.offset + self.limit()).min(self.bindings.len());
		&self.bindings[self.offset..end]
	}

	// --- Cursor
	pub(crate) fn cursor(&self) -> Option<u16> { self.visible.then_some(self.input.cursor()) }

	pub fn rel_cursor(&self) -> usize { self.cursor - self.offset }

	pub(crate) fn cursor_shape(&self) -> Option<SetCursorStyle> {
		self.visible.then_some(self.input.cursor_shape())
	}
}

impl Scrollable for Help {
	fn total(&self) -> usize { self.bindings.len() }

	fn limit(&self) -> usize {
		let p = self.padding();
		self.height.saturating_sub(p.top + /* input */ 1 + /* divider */ 1 + p.bottom) as usize
	}

	fn cursor_mut(&mut self) -> &mut usize { &mut self.cursor }

	fn offset_mut(&mut self) -> &mut usize { &mut self.offset }
}

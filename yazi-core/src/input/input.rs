use std::ops::{Deref, DerefMut};

use anyhow::Result;
use ratatui_widgets::block::Padding;
use yazi_binding::{elements::Spatial, position::Position};
use yazi_term::event::KeyEvent;
use yazi_widgets::input::InputArc;

use crate::input::{InputGuard, InputHistories, InputMutGuard};

#[derive(Default)]
pub struct Input {
	pub main:      InputMain,
	pub alt:       Option<InputArc>,
	pub histories: InputHistories,
}

impl Input {
	pub(crate) fn focus(&self) -> bool { self.main.visible || self.alt.is_some() }

	pub fn padding(&self) -> Padding { Padding::new(1, 1, 1, 1) }

	pub fn r#type(&mut self, key: &KeyEvent) -> Result<bool> {
		self.lock_mut().map_or(Ok(false), |mut guard| guard.r#type(key))
	}

	pub(crate) fn position(&self) -> Option<Position> {
		if self.main.visible {
			Some(self.main.position)
		} else if let Some(alt) = &self.alt {
			Some(alt.area().into())
		} else {
			None
		}
	}

	pub fn lock(&self) -> Option<InputGuard<'_>> {
		if self.main.visible {
			Some(InputGuard::Main(&self.main.inner))
		} else if let Some(alt) = &self.alt {
			Some(InputGuard::Alt(alt.lock()))
		} else {
			None
		}
	}

	pub fn lock_mut(&mut self) -> Option<InputMutGuard<'_>> {
		if self.main.visible {
			Some(InputMutGuard::Main(self))
		} else if let Some(alt) = &mut self.alt {
			let guard = alt.lock_arc();
			Some(InputMutGuard::Alt(self, guard))
		} else {
			None
		}
	}
}

// --- InputMain
#[derive(Default)]
pub struct InputMain {
	pub(super) inner: yazi_widgets::input::Input,
	pub name:         String,
	pub title:        String,
	pub position:     Position,
	pub visible:      bool,
}

impl Deref for InputMain {
	type Target = yazi_widgets::input::Input;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl DerefMut for InputMain {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.inner }
}

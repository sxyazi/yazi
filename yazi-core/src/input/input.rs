use std::ops::{Deref, DerefMut};

use anyhow::Result;
use ratatui_widgets::block::Padding;
use yazi_binding::position::Position;
use yazi_term::event::KeyEvent;
use yazi_widgets::input::{Input as InputWidget, InputArc};

use crate::input::{InputGuard, InputHistories, InputMutGuard};

#[derive(Default)]
pub struct Input {
	pub main:      InputMain,
	pub histories: InputHistories,
}

impl Input {
	pub(crate) fn has_focus(&self) -> bool { self.main.visible || InputArc::has_focus() }

	pub fn alt(&self) -> Option<InputArc> { InputArc::focused() }

	pub fn padding(&self) -> Padding { Padding::new(1, 1, 1, 1) }

	pub fn r#type(&mut self, key: &KeyEvent) -> Result<bool> {
		self.lock_mut().map_or(Ok(false), |mut guard| guard.r#type(key))
	}

	pub fn lock(&self) -> Option<InputGuard<'_>> {
		if self.main.visible {
			Some(InputGuard::Main(&self.main))
		} else {
			InputArc::lock_focused().map(InputGuard::Alt)
		}
	}

	pub fn lock_mut(&mut self) -> Option<InputMutGuard<'_>> {
		if self.main.visible {
			Some(InputMutGuard::Main(self))
		} else {
			Some(InputMutGuard::Alt(self, InputArc::lock_focused()?))
		}
	}
}

// --- InputMain
#[derive(Default)]
pub struct InputMain {
	inner:        InputWidget,
	pub name:     String,
	pub title:    String,
	pub position: Position,
	pub visible:  bool,
}

impl Deref for InputMain {
	type Target = InputWidget;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl DerefMut for InputMain {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.inner }
}

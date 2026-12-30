use std::ops::{Deref, DerefMut};

use parking_lot::{ArcMutexGuard, RawMutex};
use yazi_widgets::input::Input as InputWidget;

use crate::input::Input;

// --- InputGuard
pub enum InputGuard<'a> {
	Main(&'a InputWidget),
	Alt(ArcMutexGuard<RawMutex, InputWidget>),
}

impl Deref for InputGuard<'_> {
	type Target = InputWidget;

	fn deref(&self) -> &Self::Target {
		match self {
			Self::Main(main) => main,
			Self::Alt(alt) => alt,
		}
	}
}

// --- InputMutGuard
pub enum InputMutGuard<'a> {
	Main(&'a mut Input),
	Alt(&'a mut Input, ArcMutexGuard<RawMutex, InputWidget>),
}

impl Deref for InputMutGuard<'_> {
	type Target = InputWidget;

	fn deref(&self) -> &Self::Target {
		match self {
			Self::Main(input) => &input.main,
			Self::Alt(_, guard) => guard,
		}
	}
}

impl DerefMut for InputMutGuard<'_> {
	fn deref_mut(&mut self) -> &mut Self::Target {
		match self {
			Self::Main(input) => &mut input.main,
			Self::Alt(_, guard) => guard,
		}
	}
}

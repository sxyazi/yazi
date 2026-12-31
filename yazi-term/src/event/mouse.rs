use crate::{Result, bail, event::Modifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseEvent {
	pub kind:             MouseEventKind,
	pub(crate) column:    u16,
	pub(crate) row:       u16,
	pub(crate) modifiers: Modifiers,
}

// --- Kind
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseEventKind {
	Down(MouseButton),
	Up(MouseButton),
	Drag(MouseButton),
	Moved,
	ScrollDown,
	ScrollUp,
	ScrollLeft,
	ScrollRight,
}

impl MouseEventKind {
	pub(crate) fn is_button(self, button: MouseButton) -> bool {
		matches!(self, Self::Down(b) | Self::Up(b) | Self::Drag(b) if b == button)
	}

	/// Cb is the byte of a mouse input that contains the button being used, the
	/// key modifiers being held and whether the mouse is dragging or not.
	///
	/// Bit layout of cb, from low to high:
	/// - button number (bits 0–1)
	/// - shift (bit 2)
	/// - meta/alt (bit 3)
	/// - control (bit 4)
	/// - mouse is dragging (bit 5)
	/// - button number (bits 6–7)
	pub(crate) fn from_cb(cb: u8) -> Result<(Self, Modifiers)> {
		let button = (cb & 0b0000_0011) | ((cb & 0b1100_0000) >> 4);
		let dragging = cb & 0b0010_0000 != 0;

		let kind = match (button, dragging) {
			(0, false) => Self::Down(MouseButton::Left),
			(1, false) => Self::Down(MouseButton::Middle),
			(2, false) => Self::Down(MouseButton::Right),
			(8, false) => Self::Down(MouseButton::Back),
			(9, false) => Self::Down(MouseButton::Forward),
			(0, true) => Self::Drag(MouseButton::Left),
			(1, true) => Self::Drag(MouseButton::Middle),
			(2, true) => Self::Drag(MouseButton::Right),
			(3, false) => Self::Up(MouseButton::Left),
			(3 | 4 | 5, true) => Self::Moved,
			(4, false) => Self::ScrollUp,
			(5, false) => Self::ScrollDown,
			(6, false) => Self::ScrollLeft,
			(7, false) => Self::ScrollRight,
			_ => bail!(),
		};

		// Cb stores SHIFT, ALT, and CTRL in bits 2–4, in that order.
		// Modifiers defines SHIFT = 0b001, ALT = 0b010, and CTRL = 0b100,
		// so shifting Cb right by two bits aligns them.
		let modifiers = Modifiers::from_bits_truncate((cb >> 2) & 0b111);

		Ok((kind, modifiers))
	}
}

// --- Button
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
	Left,
	Middle,
	Right,
	Back,
	Forward,
}

use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD_INDIFFERENT};
use bstr::ByteVec;
use mlua::{IntoLua, Lua, LuaSerdeExt, Value};
use serde::Serialize;
use strum::{FromRepr, IntoStaticStr};
use yazi_shim::mlua::SER_OPT;

use crate::{event::mime::MimeList, parser::StateOsc72};

#[derive(Clone, Debug, Eq, IntoStaticStr, PartialEq)]
pub enum DndEvent {
	// Drag
	#[strum(serialize = "offer")]
	DragOffer(DndDragOffer),
	#[strum(serialize = "accept")]
	DragAccept(DndDragAccept),
	#[strum(serialize = "change")]
	DragChange(DndDragChange),
	#[strum(serialize = "land")]
	DragLand,
	#[strum(serialize = "mime")]
	DragMime(DndDragMime),
	#[strum(serialize = "file")]
	DragFile(DndDragFile),
	#[strum(serialize = "end")]
	DragEnd(DndDragEnd),
	#[strum(serialize = "error")]
	DragError(DndDragError),

	// Drop
	#[strum(serialize = "enter")]
	DropEnter(DndDropEnter),
	#[strum(serialize = "leave")]
	DropLeave,
	#[strum(serialize = "ready")]
	DropReady(DndDropReady),
	#[strum(serialize = "arrive")]
	DropArrive(DndDropArrive),
	#[strum(serialize = "error")]
	DropError(DndDropError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragOffer {
	x: u32,
	y: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragAccept {
	idx: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragChange {
	op: DndOp,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragMime {
	idx: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragFile {
	idx: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDragEnd {
	op:       DndOp,
	canceled: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct DndDragError {
	idx:  u32,
	name: String,
	desc: String,
}

impl IntoLua for &DndDragError {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { lua.to_value_with(self, SER_OPT) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDropEnter {
	op:    DndOp,
	x:     u32,
	y:     u32,
	mimes: MimeList,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDropReady {
	op:    DndOp,
	x:     u32,
	y:     u32,
	mimes: MimeList,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDropArrive {
	idx:             u32,
	ent:             u32,
	dir:             u32,
	kind:            u32,
	pub(crate) data: Vec<u8>,
	more:            bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DndDropError {
	idx:  u32,
	name: String,
	desc: String,
}

impl DndEvent {
	pub(crate) fn op(&self) -> Option<DndOp> {
		match self {
			Self::DragChange(e) => Some(e.op),
			Self::DragEnd(e) => Some(e.op),
			Self::DropEnter(e) => Some(e.op),
			Self::DropReady(e) => Some(e.op),
			_ => None,
		}
	}

	pub(crate) fn x(&self) -> Option<u32> {
		match self {
			Self::DragOffer(e) => Some(e.x),
			Self::DropEnter(e) => Some(e.x),
			Self::DropReady(e) => Some(e.x),
			_ => None,
		}
	}

	pub(crate) fn y(&self) -> Option<u32> {
		match self {
			Self::DragOffer(e) => Some(e.y),
			Self::DropEnter(e) => Some(e.y),
			Self::DropReady(e) => Some(e.y),
			_ => None,
		}
	}

	pub(crate) fn idx(&self) -> Option<u32> {
		match self {
			Self::DragAccept(e) => Some(e.idx),
			Self::DragMime(e) => Some(e.idx),
			Self::DragFile(e) => Some(e.idx),
			Self::DragError(e) => Some(e.idx),
			Self::DropArrive(e) => Some(e.idx),
			Self::DropError(e) => Some(e.idx),
			_ => None,
		}
	}

	pub(crate) fn ent(&self) -> Option<u32> {
		match self {
			Self::DropArrive(e) => Some(e.ent),
			_ => None,
		}
	}

	pub(crate) fn dir(&self) -> Option<u32> {
		match self {
			Self::DropArrive(e) => Some(e.dir),
			_ => None,
		}
	}

	pub(crate) fn kind(&self) -> Option<u32> {
		match self {
			Self::DropArrive(e) => Some(e.kind),
			_ => None,
		}
	}

	pub(crate) fn mimes(&self) -> Option<&MimeList> {
		match self {
			Self::DropEnter(e) => Some(&e.mimes),
			Self::DropReady(e) => Some(&e.mimes),
			_ => None,
		}
	}

	pub(crate) fn more(&self) -> Option<bool> {
		match self {
			Self::DropArrive(e) => Some(e.more),
			_ => None,
		}
	}

	pub fn is_drag(&self) -> bool {
		matches!(
			self,
			Self::DragOffer(_)
				| Self::DragAccept(_)
				| Self::DragChange(_)
				| Self::DragLand
				| Self::DragMime(_)
				| Self::DragFile(_)
				| Self::DragEnd(_)
				| Self::DragError(_)
		)
	}

	pub(crate) fn from_state(s: StateOsc72) -> Option<Self> {
		Some(match s.r#type.unwrap_or_default() {
			// Drag
			b'o' => Self::DragOffer(DndDragOffer { x: s.x.try_into().ok()?, y: s.y.try_into().ok()? }),
			b'e' if s.x == 1 => Self::DragAccept(DndDragAccept { idx: s.y.try_into().ok()? }),
			b'e' if s.x == 2 => Self::DragChange(DndDragChange { op: DndOp::from_repr(s.op)? }),
			b'e' if s.x == 3 => Self::DragLand,
			b'e' if s.x == 5 => Self::DragMime(DndDragMime { idx: s.y.try_into().ok()? }),
			b'k' => Self::DragFile(DndDragFile { idx: s.x.try_into().ok()? }),
			b'e' if s.x == 4 && s.y == 0 => Self::DragEnd(DndDragEnd {
				op:       DndOp::from_repr(s.op).unwrap_or(DndOp::Either),
				canceled: false,
			}),
			b'e' if s.x == 4 => Self::DragEnd(DndDragEnd { op: DndOp::Either, canceled: true }),
			b'E' if s.payload == b"OK" => return None,
			b'E' => {
				let (name, desc) = parse_error(s.payload)?;
				Self::DragError(DndDragError { idx: s.y.try_into().ok()?, name, desc })
			}

			// Drop
			b'm' if s.x == -1 && s.y == -1 => Self::DropLeave,
			b'm' => Self::DropEnter(DndDropEnter {
				op:    DndOp::from_repr(s.op)?,
				x:     s.x.try_into().ok()?,
				y:     s.y.try_into().ok()?,
				mimes: MimeList::new(s.payload)?,
			}),
			b'M' => Self::DropReady(DndDropReady {
				op:    DndOp::from_repr(s.op)?,
				x:     s.x.try_into().ok()?,
				y:     s.y.try_into().ok()?,
				mimes: MimeList::new(s.payload)?,
			}),
			b'r' => Self::DropArrive(DndDropArrive {
				idx:  s.x.try_into().ok()?,
				ent:  s.y.try_into().ok()?,
				dir:  s.upper_y,
				kind: s.upper_x,
				data: STANDARD_NO_PAD_INDIFFERENT.decode(&s.payload).ok()?,
				more: s.has_more,
			}),
			b'R' => {
				let (name, desc) = parse_error(s.payload)?;
				Self::DropError(DndDropError { idx: s.x.try_into().ok()?, name, desc })
			}

			_ => return None,
		})
	}
}

// --- Operation
#[derive(Clone, Copy, Debug, Eq, FromRepr, IntoStaticStr, PartialEq)]
#[strum(serialize_all = "lowercase")]
#[repr(u8)]
pub enum DndOp {
	Copy   = 1,
	Move   = 2,
	Either = 3,
}

// --- MIME list

// --- Error payload parsing
fn parse_error(payload: Vec<u8>) -> Option<(String, String)> {
	let s = payload.into_string().ok()?;
	Some(match s.split_once(':') {
		Some((name, desc)) => (name.to_owned(), desc.to_owned()),
		None if s.is_empty() => return None,
		None => (s, String::new()),
	})
}

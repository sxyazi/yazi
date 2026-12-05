use std::fmt::{self, Display};

use base64::{display::Base64Display, engine::general_purpose::STANDARD_NO_PAD_INDIFFERENT};
use mlua::{BorrowedBytes, ExternalError, FromLua, Lua, Table, Value};

use super::traits::{ListMimes, Mimelist};
use crate::MachineId;

/// Enable drag support: `OSC 72 ; t=o:x=1 ; machine id ST`
pub struct EnableDrag;

impl Display for EnableDrag {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "\x1b]72;t=o:x=1;{}\x1b\\", MachineId::get())
	}
}

/// Enable drops, optionally reporting the machine ID for remote file transfers.
pub struct EnableDrop<M>(pub M);

impl<M: Mimelist> Display for EnableDrop<M> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let id = MachineId::get();
		write!(f, "\x1b]72;t=a;{}\x1b\\\x1b]72;t=a:x=1;{id}\x1b\\", ListMimes(self.0.clone()))
	}
}

/// Disable drag support: `OSC 72 ; t=o:x=2 ST`
pub struct DisableDrag;

impl Display for DisableDrag {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("\x1b]72;t=o:x=2\x1b\\") }
}

/// Disable drop support: `OSC 72 ; t=A ST`
pub struct DisableDrop;

impl Display for DisableDrop {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("\x1b]72;t=A\x1b\\") }
}

/// Agree drag: `OSC 72 ; t=o:o=operation ST`
pub enum AgreeDrag<M> {
	Copy(M),
	Move(M),
	Either(M),
}

impl<M: Mimelist> Display for AgreeDrag<M> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Copy(mimes) => write!(f, "\x1b]72;t=o:o=1;{}\x1b\\", ListMimes(mimes.clone())),
			Self::Move(mimes) => write!(f, "\x1b]72;t=o:o=2;{}\x1b\\", ListMimes(mimes.clone())),
			Self::Either(mimes) => write!(f, "\x1b]72;t=o:o=3;{}\x1b\\", ListMimes(mimes.clone())),
		}
	}
}

/// Agree drop: `OSC 72 ; t=m:o=O ; MIME list ST`
pub enum AgreeDrop<M> {
	Reject,
	Copy(M),
	Move(M),
}

impl<M: Mimelist> Display for AgreeDrop<M> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Reject => write!(f, "\x1b]72;t=m:o=0\x1b\\"),
			Self::Copy(mimes) => write!(f, "\x1b]72;t=m:o=1;{}\x1b\\", ListMimes(mimes.clone())),
			Self::Move(mimes) => write!(f, "\x1b]72;t=m:o=2;{}\x1b\\", ListMimes(mimes.clone())),
		}
	}
}

/// Start dragging: `OSC 72 ; t=P:x=-1 ST`
pub struct StartDrag;

impl Display for StartDrag {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("\x1b]72;t=P:x=-1\x1b\\") }
}

/// Abort the drag on an I/O error: `OSC 72 ; t=E ; EIO ST`
pub(crate) struct AbortDrag;

impl Display for AbortDrag {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("\x1b]72;t=E;EIO\x1b\\") }
}

/// Read MIME data, a file, or an entry from an open directory.
pub enum ReadDrop {
	Mime(u32),
	File { idx: u32, mime: u32 },
	Entry { idx: u32, dir: u32 },
}

impl FromLua for ReadDrop {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let t = Table::from_lua(value, lua)?;
		let idx = t.raw_get("idx")?;

		Ok(match &*t.raw_get::<BorrowedBytes>("type")? {
			b"mime" => Self::Mime(idx),
			b"file" => Self::File { idx, mime: t.raw_get("mime")? },
			b"entry" => Self::Entry { idx, dir: t.raw_get("dir")? },
			_ => return Err("invalid ReadDrop type".into_lua_err()),
		})
	}
}

impl Display for ReadDrop {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			Self::Mime(idx) => write!(f, "\x1b]72;t=r:x={idx}\x1b\\"),
			Self::File { idx, mime } => write!(f, "\x1b]72;t=r:x={mime}:y={idx}\x1b\\"),
			Self::Entry { idx, dir } => write!(f, "\x1b]72;t=r:x={idx}:Y={dir}\x1b\\"),
		}
	}
}

/// Release a directory handle from an active drop.
pub struct CloseDrop(pub(crate) u32);

impl FromLua for CloseDrop {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		Ok(Self(Table::from_lua(value, lua)?.raw_get("dir")?))
	}
}

impl Display for CloseDrop {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "\x1b]72;t=r:Y={}\x1b\\", self.0)
	}
}

/// Present drag data: `OSC 72 ; t=p:x=idx ; base64 encoded data ST`
pub struct PresentDrag<'a>(pub(crate) u32, pub(crate) &'a [u8]);

impl Display for PresentDrag<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let mut it = self.1.chunks(3072);

		if let Some(chunk) = it.next() {
			let b64 = Base64Display::new(chunk, &STANDARD_NO_PAD_INDIFFERENT);
			write!(f, "\x1b]72;t=p:x={}:m={};{b64}\x1b\\", self.0, (it.len() != 0) as u8)?;
		}

		while let Some(chunk) = it.next() {
			let b64 = Base64Display::new(chunk, &STANDARD_NO_PAD_INDIFFERENT);
			write!(f, "\x1b]72;m={};{b64}\x1b\\", (it.len() != 0) as u8)?;
		}

		write!(f, "\x1b]72;t=p:x={}\x1b\\", self.0)
	}
}

/// Present data for a dragged file, directory, or symlink:
/// `OSC 72 ; t=k:x=idx:y=ent:Y=dir:X=kind:m=more ; base64 payload ST`
pub(crate) struct PresentDragFile<'a> {
	pub idx:  u32,
	pub ent:  u32,
	pub dir:  u32,
	pub kind: u32,
	pub data: &'a [u8],
}

impl Display for PresentDragFile<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let it = self.data.chunks(3072).chain(self.data.is_empty().then_some(&[][..]));

		for chunk in it {
			let b64 = Base64Display::new(chunk, &STANDARD_NO_PAD_INDIFFERENT);
			write!(
				f,
				"\x1b]72;t=k:x={}:y={}:Y={}:X={}:m={};{b64}\x1b\\",
				self.idx,
				self.ent,
				self.dir,
				self.kind,
				(!chunk.is_empty()) as u8,
			)?;
		}

		Ok(())
	}
}

/// Present drag icon data:
/// `OSC 72 ; t=p:x=-1:y=fmt:X=width:Y=height:o=opacity ; base64 payload ST`
pub struct PresentDragIcon<'a> {
	pub(crate) format:  u8,
	pub(crate) opacity: u16,
	pub(crate) width:   u32,
	pub(crate) height:  u32,
	pub(crate) data:    &'a [u8],
}

impl Display for PresentDragIcon<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let mut it = self.data.chunks(3072);

		if let Some(chunk) = it.next() {
			write!(
				f,
				"\x1b]72;t=p:x=-1:y={}:X={}:Y={}:o={}:m={};{}\x1b\\",
				self.format,
				self.width,
				self.height,
				self.opacity,
				(it.len() != 0) as u8,
				Base64Display::new(chunk, &STANDARD_NO_PAD_INDIFFERENT)
			)?;
		}

		while let Some(chunk) = it.next() {
			let b64 = Base64Display::new(chunk, &STANDARD_NO_PAD_INDIFFERENT);
			write!(f, "\x1b]72;m={};{b64}\x1b\\", (it.len() != 0) as u8)?;
		}

		Ok(())
	}
}

/// Finish requesting dropped data: `OSC 72 ; t=r:o=operation ST`
#[derive(Clone, Copy)]
pub enum FinishDrop {
	Reject = 0,
	Copy   = 1,
	Move   = 2,
}

impl FromLua for FinishDrop {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let t = Table::from_lua(value, lua)?;
		Ok(match &*t.raw_get::<BorrowedBytes>("type")? {
			b"reject" => Self::Reject,
			b"copy" => Self::Copy,
			b"move" => Self::Move,
			_ => return Err("invalid FinishDrop type".into_lua_err()),
		})
	}
}

impl Display for FinishDrop {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "\x1b]72;t=r:o={}\x1b\\", *self as u8)
	}
}

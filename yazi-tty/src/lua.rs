use std::io::Write;

use mlua::{BorrowedBytes, BorrowedStr, ExternalError, FromLua, IntoLuaMulti, Lua, MultiValue, Table, UserData, UserDataMethods, Value};
use yazi_shim::{fs::Error, mlua::{ByteString, LuaTableExt}};

use crate::{Tty, sequence::{AbortDrag, AgreeDrag, AgreeDrop, CloseDrop, FinishDrop, PresentDrag, PresentDragFile, PresentDragIcon, ReadClipboard, ReadDrop, StartDrag, WriteClipboardData, WriteClipboardHead, WriteClipboardTail}};

impl Tty {
	fn queue(&self, lua: &Lua, kind: &[u8], t: Table) -> mlua::Result<MultiValue> {
		let mut w = self.writer();

		let result = match kind {
			b"Print" => {
				write!(w, "{}", t.raw_get::<ByteString>(1)?)
			}

			// DnD
			b"AgreeDrag" => {
				let it = t.raw_get::<Table>("mimes")?.sequence_iter::<ByteString>(lua).flatten();
				write!(w, "{}", match &*t.raw_get::<BorrowedBytes>("type")? {
					b"copy" => AgreeDrag::Copy(it),
					b"move" => AgreeDrag::Move(it),
					b"either" => AgreeDrag::Either(it),
					_ => return Err("invalid AgreeDrag type".into_lua_err()),
				})
			}
			b"AgreeDrop" => {
				let it = t.raw_get::<Table>("mimes")?.sequence_iter::<ByteString>(lua).flatten();
				write!(w, "{}", match &*t.raw_get::<BorrowedBytes>("type")? {
					b"reject" => AgreeDrop::Reject,
					b"copy" => AgreeDrop::Copy(it),
					b"move" => AgreeDrop::Move(it),
					_ => return Err("invalid AgreeDrop type".into_lua_err()),
				})
			}
			b"StartDrag" => write!(w, "{StartDrag}"),
			b"AbortDrag" => write!(w, "{AbortDrag}"),
			b"ReadDrop" => write!(w, "{}", ReadDrop::from_lua(Value::Table(t), lua)?),
			b"CloseDrop" => write!(w, "{}", CloseDrop::from_lua(Value::Table(t), lua)?),
			b"PresentDrag" => {
				write!(w, "{}", PresentDrag(t.raw_get("idx")?, &t.raw_get::<BorrowedBytes>("data")?))
			}
			b"PresentDragFile" => {
				write!(w, "{}", PresentDragFile {
					idx:  t.raw_get("idx")?,
					ent:  t.raw_get("ent")?,
					dir:  t.raw_get("dir")?,
					kind: t.raw_get("kind")?,
					data: &t.raw_get::<BorrowedBytes>("data")?,
				})
			}
			b"PresentDragIcon" => {
				write!(w, "{}", PresentDragIcon {
					format:  t.raw_get("format")?,
					opacity: t.raw_get("opacity")?,
					width:   t.raw_get("width")?,
					height:  t.raw_get("height")?,
					data:    &t.raw_get::<BorrowedBytes>("data")?,
				})
			}
			b"FinishDrop" => write!(w, "{}", FinishDrop::from_lua(Value::Table(t), lua)?),

			// Clipboard
			b"ReadClipboard" => {
				write!(w, "{}", ReadClipboard {
					mimes:   t.raw_get::<Table>("mimes")?.sequence_iter::<ByteString>(lua).flatten(),
					pw:      &t.raw_get::<BorrowedStr>("pw")?,
					name:    &t.raw_get::<BorrowedStr>("name")?,
					primary: t.raw_get("primary")?,
				})
			}
			b"WriteClipboard" => {
				write!(w, "{WriteClipboardHead}")?;
				for v in t.sequence_values::<Table>() {
					let v = v?;
					write!(w, "{}", WriteClipboardData {
						mime:    &v.raw_get::<BorrowedStr>("mime")?,
						payload: &v.raw_get::<BorrowedBytes>("payload")?,
						aliases: v.raw_get::<Table>("aliases")?.sequence_iter::<ByteString>(lua).flatten(),
					})?;
				}
				write!(w, "{WriteClipboardTail}")
			}

			_ => return Err("invalid sequence kind".into_lua_err()),
		};

		match result {
			Ok(()) => true.into_lua_multi(lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(lua),
		}
	}
}

impl UserData for &'static Tty {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		methods
			.add_method("queue", |lua, &me, (kind, t): (BorrowedBytes, Table)| me.queue(lua, &kind, t));

		methods.add_method("flush", |lua, &me, ()| match me.writer().flush() {
			Ok(()) => true.into_lua_multi(lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(lua),
		});
	}
}

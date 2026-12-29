use base64::{Engine, engine::general_purpose::STANDARD_PAD_INDIFFERENT};
use bstr::{ByteSlice, ByteVec};
use yazi_shim::bytes::BytesExt;

use crate::{ParseError, Result, bail, dnd::DropState, parser::{Parser, State, strip_osc_terminator}};

impl Parser {
	pub(super) fn parse_osc72(&mut self) -> Result<()> {
		debug_assert!(self.seq.starts_with(b"\x1b]72;"));
		debug_assert!(self.seq.ends_with(b"\x1b\\"));

		let seq = &self.seq[5..self.seq.len() - 2];
		let (meta, payload) = seq.split_byte_once(b';').unwrap_or((seq, &[]));
		let meta = meta.to_str()?;

		let State::Osc72(state) = &mut self.state else { unreachable!() };
		state.has_more = false; // reset has_more for this new sequence

		for part in meta.split(':') {
			match part.split_once('=').ok_or(ParseError::Invalid)? {
				("t", v) if let Some(b) = v.bytes().next() => state.r#type = Some(b),
				("o", v) => state.op = v.parse()?,
				("x", v) => state.x = v.parse()?,
				("y", v) => state.y = v.parse()?,
				("X", v) => state.upper_x = v.parse()?,
				("Y", v) => state.upper_y = v.parse()?,
				("T", "1") => state.link_dir = Some(false),
				("T", "2") => state.link_dir = Some(true),
				("m", "1") => state.has_more = true,
				_ => {}
			}
		}

		// Stream file data to disk without buffering it as MIME data or emitting events.
		if state.is_entry_reply() {
			DropState::consume(state, payload);
			return Err(ParseError::Ignored);
		}

		// For `t=r`, the presence of a payload indicates more data is coming,
		// even if `m=1` is not set.
		if state.r#type == Some(b'r') && !payload.is_empty() {
			state.has_more = true;
		}

		// Limit payload size to 1MiB to prevent potential DoS
		if state.payload.len() + payload.len() > 1 << 20 {
			bail!();
		}

		state.payload.extend(payload);
		Ok(())
	}

	pub(super) fn parse_osc5522(&mut self) -> Result<()> {
		let seq = strip_osc_terminator(&self.seq)?;
		debug_assert!(seq.starts_with(b"\x1b]5522;"));

		let seq = &seq[7..];
		let (meta, payload) = seq.split_byte_once(b';').unwrap_or((seq, &[]));
		let meta = meta.to_str()?;

		let State::Osc5522(state) = &mut self.state else { unreachable!() };
		state.status.clear(); // reset status for this new sequence
		state.has_more = false; // reset has_more for this new sequence

		for part in meta.split(':') {
			match part.split_once('=').ok_or(ParseError::Invalid)? {
				("type", v) => state.write = v == "write",
				("loc", v) => state.primary = v == "primary",
				("mime", v) => {
					let s = STANDARD_PAD_INDIFFERENT.decode(v)?.into_string()?;
					if state.mimes.last() != Some(&s) {
						state.mimes.push(s);
					}
				}
				("pw", v) => state.pw = STANDARD_PAD_INDIFFERENT.decode(v)?.into_string()?,
				("status", v) => {
					state.status = v.into();
					state.has_more = matches!(v, "OK" | "DATA");
				}
				_ => {}
			}
		}

		let len = state.len();
		if len > 16 << 20 || state.mimes.len() > 1024 {
			bail!();
		} else if state.status != "DATA" {
			return Ok(());
		}

		// Decode now since each payload may have its own padding.
		let payload = STANDARD_PAD_INDIFFERENT.decode(payload)?;
		if len.saturating_add(payload.len()) > 16 << 20 {
			bail!();
		} else if state.payload.len() < state.mimes.len() {
			state.payload.push(payload);
		} else {
			state.payload.last_mut().ok_or(ParseError::Invalid)?.extend(payload);
		}

		Ok(())
	}
}

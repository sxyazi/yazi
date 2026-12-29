use std::borrow::Cow;

use bstr::ByteSlice;
use mlua::chunk::{AsChunk, ChunkMode};
use yazi_shared::natsort;
use yazi_shim::CompactString;

pub struct Chunk {
	pub(crate) mode:  ChunkMode,
	pub(crate) bytes: Cow<'static, [u8]>,
	pub(crate) since: CompactString,
	pub sync_peek:    bool,
	pub sync_entry:   bool,
}

impl Chunk {
	pub(crate) fn compatible(&self) -> bool {
		let s = yazi_version::version();
		natsort(s.as_bytes(), self.since.as_bytes(), false) != std::cmp::Ordering::Less
	}

	fn analyze(&mut self) {
		for line in self.bytes.lines() {
			if line.trim_ascii().is_empty() {
				continue;
			};

			let Some(rest) = line.strip_prefix(b"---") else { break };
			let rest = rest.trim_ascii();

			let Some((tag, value)) = rest.split_once(|&b| b == b' ' || b == b'\t') else { break };
			match (tag.trim_ascii(), value.trim_ascii()) {
				(b"@sync", b"peek") => self.sync_peek = true,
				(b"@sync", b"entry") => self.sync_entry = true,

				(b"@since", b"") => continue,
				(b"@since", b) => self.since = CompactString::from_utf8_lossy(b),

				(_, []) => break,
				(b, _) if b.strip_prefix(b"@").unwrap_or(b"").is_empty() => break,
				_ => continue,
			}
		}
	}
}

impl<T> From<T> for Chunk
where
	T: Into<Cow<'static, [u8]>>,
{
	fn from(b: T) -> Self {
		let mut chunk = Self {
			mode:       ChunkMode::Text,
			bytes:      b.into(),
			since:      CompactString::default(),
			sync_entry: false,
			sync_peek:  false,
		};
		chunk.analyze();
		chunk
	}
}

impl AsChunk for &Chunk {
	fn mode(&self) -> Option<ChunkMode> { Some(self.mode) }

	fn source<'a>(&self) -> std::io::Result<Cow<'a, [u8]>>
	where
		Self: 'a,
	{
		Ok(Cow::Borrowed(&self.bytes))
	}
}

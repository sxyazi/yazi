use std::fmt::{self, Display};

pub trait BytesExt {
	fn contains_seq(&self, needle: &[u8]) -> bool;

	fn display(&self) -> impl Display;

	fn kebab_cased(&self) -> bool;

	fn non_empty(&self) -> Option<&[u8]>;

	fn snake_cased(&self) -> bool;

	fn split_byte_once(&self, byte: u8) -> Option<(&[u8], &[u8])>;

	fn split_seq_once(&self, sep: &[u8]) -> Option<(&[u8], &[u8])>;
}

impl BytesExt for [u8] {
	#[inline]
	fn contains_seq(&self, needle: &[u8]) -> bool { memchr::memmem::find(self, needle).is_some() }

	fn display(&self) -> impl Display {
		fmt::from_fn(|f| {
			for chunk in self.utf8_chunks() {
				chunk.valid().fmt(f)?;
				if !chunk.invalid().is_empty() {
					char::REPLACEMENT_CHARACTER.fmt(f)?;
				}
			}
			Ok(())
		})
	}

	fn kebab_cased(&self) -> bool {
		self.iter().all(|&b| matches!(b, b'0'..=b'9' | b'a'..=b'z' | b'-'))
	}

	fn non_empty(&self) -> Option<&[u8]> { (!self.is_empty()).then_some(self) }

	fn snake_cased(&self) -> bool {
		self.iter().all(|&b| matches!(b, b'0'..=b'9' | b'a'..=b'z' | b'_'))
	}

	#[inline]
	fn split_byte_once(&self, byte: u8) -> Option<(&[u8], &[u8])> {
		let i = memchr::memchr(byte, self)?;
		Some((&self[..i], &self[i + 1..]))
	}

	#[inline]
	fn split_seq_once(&self, sep: &[u8]) -> Option<(&[u8], &[u8])> {
		let idx = memchr::memmem::find(self, sep)?;
		let (a, b) = self.split_at(idx);
		Some((a, &b[sep.len()..]))
	}
}

use std::str::SplitWhitespace;

use bstr::ByteVec;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MimeList(String);

impl MimeList {
	pub(crate) fn new(b: Vec<u8>) -> Option<Self> { Some(Self(b.into_string().ok()?)) }

	pub(crate) fn iter(&self) -> SplitWhitespace<'_> { self.0.split_whitespace() }
}

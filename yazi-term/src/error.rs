use std::num;

use bstr::{FromUtf8Error, Utf8Error};

pub(crate) type Result<T, E = ParseError> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
	/// Malformed or unrecognized byte sequence.
	#[error("invalid or unrecognized byte sequence")]
	Invalid,
	/// Recognised sequence that should not be emitted as an event.
	#[error("recognised sequence that should be ignored")]
	Ignored,
	/// The sequence is not yet complete; more bytes are needed before it can be
	/// parsed.
	#[error("incomplete sequence; more bytes are needed")]
	Incomplete,
}

impl From<Utf8Error> for ParseError {
	fn from(_: Utf8Error) -> Self { Self::Invalid }
}

impl From<FromUtf8Error> for ParseError {
	fn from(_: FromUtf8Error) -> Self { Self::Invalid }
}

impl From<num::ParseIntError> for ParseError {
	fn from(_: num::ParseIntError) -> Self { Self::Invalid }
}

impl From<num::TryFromIntError> for ParseError {
	fn from(_: num::TryFromIntError) -> Self { Self::Invalid }
}

impl From<base64::DecodeError> for ParseError {
	fn from(_: base64::DecodeError) -> Self { Self::Invalid }
}

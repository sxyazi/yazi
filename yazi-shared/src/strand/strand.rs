use std::{borrow::Cow, cmp::Ordering, ffi::{OsStr, OsString}, fmt::{self, Display}, hash::{Hash, Hasher}};

use anyhow::Result;
use yazi_shim::{OptionExt, bytes::BytesExt, wtf8::FromWtf8};

use crate::strand::{AsStrand, StrandBuf, StrandCow, StrandError, StrandKind};

// --- Strand
#[derive(Clone, Copy, Debug, Eq)]
pub enum Strand<'p> {
	Os(&'p OsStr),
	Utf8(&'p str),
	Bytes(&'p [u8]),
}

impl Default for Strand<'_> {
	fn default() -> Self { Self::Utf8("") }
}

impl<'a> From<&'a OsStr> for Strand<'a> {
	fn from(value: &'a OsStr) -> Self { Self::Os(value) }
}

impl<'a> From<&'a str> for Strand<'a> {
	fn from(value: &'a str) -> Self { Self::Utf8(value) }
}

impl<'a> From<&'a [u8]> for Strand<'a> {
	fn from(value: &'a [u8]) -> Self { Self::Bytes(value) }
}

impl<'a> From<&'a StrandBuf> for Strand<'a> {
	fn from(value: &'a StrandBuf) -> Self {
		match value {
			StrandBuf::Os(s) => Self::Os(s),
			StrandBuf::Utf8(s) => Self::Utf8(s),
			StrandBuf::Bytes(s) => Self::Bytes(s),
		}
	}
}

impl PartialEq for Strand<'_> {
	fn eq(&self, other: &Self) -> bool {
		match *other {
			Self::Os(s) => *self == s,
			Self::Utf8(s) => *self == s,
			Self::Bytes(b) => *self == b,
		}
	}
}

impl PartialEq<&OsStr> for Strand<'_> {
	fn eq(&self, other: &&OsStr) -> bool {
		match *self {
			Self::Os(s) => s == *other,
			Self::Utf8(s) => s == *other,
			Self::Bytes(b) => b == other.as_encoded_bytes(),
		}
	}
}

impl PartialEq<&str> for Strand<'_> {
	fn eq(&self, other: &&str) -> bool {
		match *self {
			Self::Os(s) => s == *other,
			Self::Utf8(s) => s == *other,
			Self::Bytes(b) => b == other.as_bytes(),
		}
	}
}

impl PartialEq<&[u8]> for Strand<'_> {
	fn eq(&self, other: &&[u8]) -> bool {
		match *self {
			Self::Os(s) => s.as_encoded_bytes() == *other,
			Self::Utf8(s) => s.as_bytes() == *other,
			Self::Bytes(b) => b == *other,
		}
	}
}

impl Ord for Strand<'_> {
	fn cmp(&self, other: &Self) -> Ordering { self.encoded_bytes().cmp(other.encoded_bytes()) }
}

impl PartialOrd for Strand<'_> {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}

impl Hash for Strand<'_> {
	fn hash<H: Hasher>(&self, state: &mut H) { self.encoded_bytes().hash(state); }
}

impl<'p> OptionExt<StrandBuf> for Option<Strand<'p>> {
	fn owned(self) -> Option<StrandBuf> { self.map(Strand::to_owned) }
}

impl<'a> Strand<'a> {
	#[inline]
	pub fn as_cow(self) -> StrandCow<'a> { self.into() }

	pub fn as_os(self) -> Result<&'a OsStr, StrandError> {
		match self {
			Self::Os(s) => Ok(s),
			Self::Utf8(s) => Ok(OsStr::new(s)),
			Self::Bytes(b) => OsStr::from_wtf8(b).map_err(|_| StrandError::AsOs),
		}
	}

	#[inline]
	pub(crate) fn as_os_path(self) -> Result<&'a std::path::Path, StrandError> {
		self.as_os().map(std::path::Path::new)
	}

	#[inline]
	pub fn to_os(self) -> Result<OsString, StrandError> { self.as_os().map(OsStr::to_os_string) }

	#[inline]
	pub(crate) fn as_unix_path(self) -> &'a typed_path::UnixPath {
		typed_path::UnixPath::new(self.encoded_bytes())
	}

	pub(crate) fn as_utf8(self) -> Result<&'a str, StrandError> {
		match self {
			Self::Os(s) => s.to_str().ok_or(StrandError::AsUtf8),
			Self::Utf8(s) => Ok(s),
			Self::Bytes(b) => str::from_utf8(b).map_err(|_| StrandError::AsUtf8),
		}
	}

	#[cfg(windows)]
	pub fn backslash_to_slash(self) -> super::StrandCow<'a> {
		let bytes = self.encoded_bytes();

		// Fast path to skip if there are no backslashes
		let skip_len = bytes.iter().take_while(|&&b| b != b'\\').count();
		if skip_len >= bytes.len() {
			return self.into();
		}

		let (skip, rest) = bytes.split_at(skip_len);
		let mut out = Vec::new();
		out.reserve_exact(bytes.len());
		out.extend(skip);

		for &b in rest {
			out.push(if b == b'\\' { b'/' } else { b });
		}
		unsafe { StrandBuf::from_encoded_bytes(self.kind(), out) }.into()
	}

	pub(crate) fn contains(self, x: impl AsStrand) -> bool {
		memchr::memmem::find(self.encoded_bytes(), x.as_strand().encoded_bytes()).is_some()
	}

	pub fn display(self) -> impl Display {
		fmt::from_fn(move |f| match self {
			Strand::Os(s) => s.display().fmt(f),
			Strand::Utf8(s) => s.fmt(f),
			Strand::Bytes(b) => b.display().fmt(f),
		})
	}

	#[inline]
	pub fn encoded_bytes(self) -> &'a [u8] {
		match self {
			Self::Os(s) => s.as_encoded_bytes(),
			Self::Utf8(s) => s.as_bytes(),
			Self::Bytes(b) => b,
		}
	}

	pub(crate) fn ends_with(self, needle: impl AsStrand) -> bool {
		self.encoded_bytes().ends_with(needle.as_strand().encoded_bytes())
	}

	pub fn eq_ignore_ascii_case(self, other: impl AsStrand) -> bool {
		self.encoded_bytes().eq_ignore_ascii_case(other.as_strand().encoded_bytes())
	}

	pub(crate) fn is_empty(self) -> bool { self.encoded_bytes().is_empty() }

	pub(crate) fn kind(self) -> StrandKind {
		match self {
			Self::Utf8(_) => StrandKind::Utf8,
			Self::Os(_) => StrandKind::Os,
			Self::Bytes(_) => StrandKind::Bytes,
		}
	}

	pub fn len(self) -> usize { self.encoded_bytes().len() }

	pub fn non_empty(self) -> Option<Self> { (!self.is_empty()).then_some(self) }

	pub fn starts_with(self, needle: impl AsStrand) -> bool {
		self.encoded_bytes().starts_with(needle.as_strand().encoded_bytes())
	}

	pub(crate) fn starts_with_ignore_ascii_case(self, needle: impl AsStrand) -> bool {
		let haystack = self.encoded_bytes();
		let needle = needle.as_strand().encoded_bytes();
		haystack.len() >= needle.len() && haystack[..needle.len()].eq_ignore_ascii_case(needle)
	}

	pub fn strip_prefix(self, prefix: impl AsStrand) -> Option<Self> {
		let rest = self.encoded_bytes().strip_prefix(prefix.as_strand().encoded_bytes())?;
		Self::with(self.kind(), rest).ok()
	}

	#[inline]
	pub fn to_cow(self) -> StrandCow<'static> { self.to_owned().into() }

	pub fn to_owned(self) -> StrandBuf {
		match self {
			Self::Os(s) => s.into(),
			Self::Utf8(s) => s.into(),
			Self::Bytes(b) => b.into(),
		}
	}

	pub fn to_str(self) -> Result<&'a str, std::str::Utf8Error> {
		str::from_utf8(self.encoded_bytes())
	}

	pub fn to_string_lossy(self) -> Cow<'a, str> { String::from_utf8_lossy(self.encoded_bytes()) }

	pub(crate) fn with<K, S>(kind: K, strand: &'a S) -> Result<Self>
	where
		K: Into<StrandKind>,
		S: ?Sized + AsStrand,
	{
		let strand = strand.as_strand();
		Ok(match kind.into() {
			StrandKind::Utf8 => Self::Utf8(strand.as_utf8()?),
			StrandKind::Os => Self::Os(strand.as_os()?),
			StrandKind::Bytes => Self::Bytes(strand.encoded_bytes()),
		})
	}
}

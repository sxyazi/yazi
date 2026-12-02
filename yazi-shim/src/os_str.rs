use std::{ffi::OsStr, path::Path};

pub trait OsStrExt2 {
	fn is_filename(&self) -> bool;

	fn non_empty(&self) -> Option<&OsStr>;

	fn strip_ascii_prefix(&self, prefix: &str) -> Option<&OsStr>;
}

impl OsStrExt2 for OsStr {
	fn is_filename(&self) -> bool { Path::new(self).file_name() == Some(self) }

	fn non_empty(&self) -> Option<&OsStr> { (!self.is_empty()).then_some(self) }

	fn strip_ascii_prefix(&self, prefix: &str) -> Option<&OsStr> {
		if !prefix.is_ascii() {
			return None;
		}

		let rest = self.as_encoded_bytes().strip_prefix(prefix.as_bytes())?;
		Some(unsafe { OsStr::from_encoded_bytes_unchecked(rest) })
	}
}

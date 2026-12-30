use std::ffi::OsStr;

use crate::{OsStrExt2, bytes::BytesExt};

pub trait StrExt {
	fn is_filename(&self) -> bool;

	fn kebab_cased(&self) -> bool;

	fn non_empty(&self) -> Option<&str>;
}

impl StrExt for str {
	fn is_filename(&self) -> bool { OsStr::new(self).is_filename() }

	fn kebab_cased(&self) -> bool { self.as_bytes().kebab_cased() }

	fn non_empty(&self) -> Option<&str> { (!self.is_empty()).then_some(self) }
}

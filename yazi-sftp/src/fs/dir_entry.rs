use std::sync::Arc;

use typed_path::UnixPathBuf;

use crate::fs::Attrs;

pub struct DirEntry {
	pub(super) dir:       Arc<typed_path::UnixPathBuf>,
	pub(super) name:      Vec<u8>,
	pub(super) long_name: Vec<u8>,
	pub(super) attrs:     Attrs,
}

impl DirEntry {
	#[must_use]
	pub fn path(&self) -> UnixPathBuf { self.dir.join(&self.name) }

	pub fn name(&self) -> &[u8] { &self.name }

	pub fn attrs(&self) -> &Attrs { &self.attrs }

	pub fn nlink(&self) -> Option<u64> {
		let field = self.long_name.split(u8::is_ascii_whitespace).filter(|s| !s.is_empty()).nth(1)?;
		str::from_utf8(field).ok()?.parse().ok()
	}
}

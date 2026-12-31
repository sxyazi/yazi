use std::io;

pub struct NamedSharedMemory {
	pub(super) name:    Vec<u8>,
	#[cfg(windows)]
	pub(super) _handle: std::os::windows::io::OwnedHandle,
}

impl NamedSharedMemory {
	pub fn name(&self) -> &[u8] { &self.name }

	pub fn disarm(mut self) { self.name.clear(); }

	#[cfg(any(unix, windows))]
	pub(super) fn random_name(prefix: &[u8]) -> io::Result<Vec<u8>> {
		use data_encoding::BASE32_NOPAD;
		use rand::{TryRng, rngs::SysRng};

		let mut bytes = [0; 15];
		SysRng.try_fill_bytes(&mut bytes)?;

		let mut name = Vec::with_capacity(prefix.len() + 24);
		name.extend_from_slice(prefix);
		name.extend_from_slice(BASE32_NOPAD.encode_mut_str(&bytes, &mut [0; 24]).as_bytes());

		Ok(name)
	}
}

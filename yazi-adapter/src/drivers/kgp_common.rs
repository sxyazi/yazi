use std::{io::{self, Write}, ops::Deref, process, sync::LazyLock};

use base64::{Engine, engine::general_purpose};
use yazi_ffi::shm::NamedSharedMemory;

pub(super) fn kgp_id() -> u32 {
	static ID: LazyLock<u32> = LazyLock::new(|| process::id() % (0xffffff + 1));
	*ID
}

// --- KgpPayload
pub(super) struct KgpPayload {
	bytes: Vec<u8>,
	shm:   Option<NamedSharedMemory>,
}

impl Deref for KgpPayload {
	type Target = [u8];

	fn deref(&self) -> &Self::Target { &self.bytes }
}

impl KgpPayload {
	pub(super) fn new(cap: usize) -> Self { Self { bytes: Vec::with_capacity(cap), shm: None } }

	pub(super) fn with(cap: usize, shm: NamedSharedMemory) -> Self {
		Self { bytes: Vec::with_capacity(cap), shm: Some(shm) }
	}

	pub(super) fn name(&self) -> String {
		let Some(shm) = &self.shm else { return String::new() };
		general_purpose::STANDARD.encode(shm.name())
	}

	pub(super) fn disarm(self) {
		if let Some(shm) = self.shm {
			shm.disarm();
		}
	}
}

impl Write for KgpPayload {
	fn write(&mut self, buf: &[u8]) -> io::Result<usize> { self.bytes.write(buf) }

	fn flush(&mut self) -> io::Result<()> { self.bytes.flush() }
}

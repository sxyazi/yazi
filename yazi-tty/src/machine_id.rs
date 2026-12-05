use std::{fmt::Write, sync::OnceLock};

use ring::hmac;
use yazi_shim::StrExt;

pub(crate) struct MachineId;

impl MachineId {
	pub(crate) fn get() -> &'static str {
		static ID: OnceLock<String> = OnceLock::new();

		ID.get_or_init(|| {
			let id = Self::imp().unwrap_or_default();
			let Some(id) = id.trim().non_empty() else { return String::new() };

			let key = hmac::Key::new(hmac::HMAC_SHA256, b"tty-dnd-protocol-machine-id");
			let mut text = String::with_capacity(66);
			text.push_str("1:");
			for b in hmac::sign(&key, id.as_bytes()).as_ref() {
				write!(text, "{b:02x}").unwrap();
			}
			text
		})
	}

	#[cfg(target_os = "macos")]
	fn imp() -> Option<String> {
		let mut uuid = [0; 16];
		let timeout = libc::timespec { tv_sec: 0, tv_nsec: 100_000_000 };
		if unsafe { libc::gethostuuid(uuid.as_mut_ptr(), &timeout) } != 0 {
			return None;
		}

		let mut id = String::with_capacity(36);
		for (i, b) in uuid.into_iter().enumerate() {
			if matches!(i, 4 | 6 | 8 | 10) {
				id.push('-');
			}
			write!(id, "{b:02X}").unwrap();
		}
		Some(id)
	}

	#[cfg(windows)]
	fn imp() -> Option<String> {
		windows_registry::LOCAL_MACHINE
			.open(r"SOFTWARE\Microsoft\Cryptography")
			.ok()?
			.get_string("MachineGuid")
			.ok()
	}

	#[cfg(not(any(windows, target_os = "macos")))]
	fn imp() -> Option<String> { std::fs::read_to_string("/etc/machine-id").ok() }
}

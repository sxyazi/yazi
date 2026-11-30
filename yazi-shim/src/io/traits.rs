use std::io::{self, ErrorKind};

use yazi_macro::win_either;

use super::ExtendedKind;

pub trait ErrorExt {
	/// Whether a directory move may need traversal to resolve a destination conflict.
	/// Only use this after confirming the source is a directory.
	fn is_dir_conflict(&self) -> bool;

	/// Whether path resolution encountered a loop or exceeded the symbolic link limit.
	fn is_filesystem_loop(&self) -> bool;

	fn extended_kind(&self) -> Option<ExtendedKind>;
}

impl ErrorExt for io::Error {
	fn is_dir_conflict(&self) -> bool {
		match self.kind() {
			ErrorKind::IsADirectory => true, // Moving a directory across devices
			ErrorKind::NotADirectory => true, // Moving a directory onto a file/symlink
			ErrorKind::DirectoryNotEmpty => true, // Moving a directory onto a non-empty directory
			ErrorKind::AlreadyExists => true, // Moving a directory onto an existing file or directory
			_ => false,
		}
	}

	fn is_filesystem_loop(&self) -> bool {
		let code =
			win_either!(windows_sys::Win32::Foundation::ERROR_CANT_RESOLVE_FILENAME as i32, libc::ELOOP);

		self.kind() == io::Error::from_raw_os_error(code).kind()
	}

	fn extended_kind(&self) -> Option<ExtendedKind> {
		self.get_ref()?.downcast_ref::<ExtendedKind>().copied()
	}
}

use std::{fs::File, io::{self, ErrorKind, Write}, ptr};

use rustix::{fs::{Mode, ftruncate}, mm::{self, MapFlags, ProtFlags}, shm::{self, OFlags}};

use super::NamedSharedMemory;

impl Drop for NamedSharedMemory {
	fn drop(&mut self) {
		if !self.name.is_empty() {
			_ = shm::unlink(&self.name);
		}
	}
}

impl NamedSharedMemory {
	pub fn new(data: &[u8]) -> io::Result<Self> {
		if data.is_empty() {
			return Err(io::Error::new(ErrorKind::InvalidInput, "empty shared memory"));
		}

		let name = Self::random_name(b"/yazi-")?;
		let fd =
			shm::open(&name, OFlags::CREATE | OFlags::EXCL | OFlags::RDWR, Mode::RUSR | Mode::WUSR)?;

		// Resize the shared memory object to the desired size
		let shm = Self { name };
		ftruncate(&fd, data.len() as u64)?;

		// Write the data to the shared memory object
		if cfg!(any(
			target_os = "linux",
			target_os = "freebsd",
			target_os = "openbsd",
			target_os = "netbsd",
			target_os = "illumos"
		)) {
			File::from(fd).write_all(data)?;
		} else {
			let ptr = unsafe {
				mm::mmap(ptr::null_mut(), data.len(), ProtFlags::WRITE, MapFlags::SHARED, &fd, 0)
			}?;

			unsafe { ptr::copy_nonoverlapping(data.as_ptr(), ptr.cast(), data.len()) };
			unsafe { mm::munmap(ptr, data.len()) }?;
		}

		Ok(shm)
	}
}

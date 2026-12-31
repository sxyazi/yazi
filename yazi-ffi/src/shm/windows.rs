use std::{io::{self, ErrorKind}, os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle}, ptr};

use windows_sys::Win32::{Foundation::INVALID_HANDLE_VALUE, System::Memory::{CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile}};

use super::NamedSharedMemory;

impl NamedSharedMemory {
	pub fn new(data: &[u8]) -> io::Result<Self> {
		if data.is_empty() {
			return Err(io::Error::new(ErrorKind::InvalidInput, "empty shared memory"));
		}

		let name = Self::random_name(b"yazi-")?;
		let wide: Vec<u16> = name.iter().map(|&b| b as u16).chain([0]).collect();

		let size = data.len() as u64;
		let handle = unsafe {
			CreateFileMappingW(
				INVALID_HANDLE_VALUE,
				ptr::null(),
				PAGE_READWRITE,
				(size >> 32) as u32,
				size as u32,
				wide.as_ptr(),
			)
		};
		if handle.is_null() {
			return Err(io::Error::last_os_error());
		}

		let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
		let view = unsafe { MapViewOfFile(handle.as_raw_handle(), FILE_MAP_WRITE, 0, 0, data.len()) };
		if view.Value.is_null() {
			return Err(io::Error::last_os_error());
		}

		unsafe {
			ptr::copy_nonoverlapping(data.as_ptr(), view.Value.cast(), data.len());
			UnmapViewOfFile(view);
		}
		Ok(Self { name, _handle: handle })
	}
}

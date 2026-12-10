use std::{fs::{File, OpenOptions}, io, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path};

use windows_sys::Win32::{Foundation::{ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, HANDLE}, Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_STANDARD_INFO, FileIdInfo, FileStandardInfo, GetFileInformationByHandle, GetFileInformationByHandleEx}};
use yazi_macro::ok_or_not_found;
use yazi_shim::bool_ok;

use super::{Identity, Sameness};

impl Identity {
	pub(crate) fn same_entry_any<'a, I>(a: &Path, paths: I) -> io::Result<Sameness>
	where
		I: IntoIterator<Item = &'a Path>,
	{
		let mut result = None;
		let left = Self::open(a, FILE_FLAG_OPEN_REPARSE_POINT)?;
		let id = Self::file_id(&left)?;

		for b in paths {
			let right = ok_or_not_found!(Self::open(b, FILE_FLAG_OPEN_REPARSE_POINT), e => {
				result.get_or_insert(Err(e));
				continue;
			});

			result = Some(Ok(Sameness::Different));
			if Self::file_id(&right)? == id && Self::same_entry_path(a, b)? {
				return Ok(Sameness::Same);
			}
		}

		result.unwrap_or(Ok(Sameness::Different))
	}

	pub(crate) fn same_file_impl(a: &Path, b: &Path) -> io::Result<Sameness> {
		let left = Self::open(a, 0)?;
		let right = Self::open(b, 0)?;

		Ok((Self::file_id(&left)? == Self::file_id(&right)?).into())
	}

	pub(crate) fn same_symlink_target(a: &Path, b: &Path, right: &File) -> io::Result<bool> {
		let left = Self::open(a, 0)?;
		if Self::file_id(&left)? != Self::file_id(right)? {
			return Ok(false);
		}

		let mut info = FILE_STANDARD_INFO::default();
		bool_ok(unsafe {
			GetFileInformationByHandleEx(
				left.as_raw_handle() as HANDLE,
				FileStandardInfo,
				(&raw mut info).cast(),
				size_of::<FILE_STANDARD_INFO>() as u32,
			)
		})?;

		Ok(info.NumberOfLinks == 1 || Self::same_entry_path(a, b)?)
	}

	pub(crate) fn same_hardlink_target(
		a: &Path,
		b: &Path,
		left: &File,
		right: &File,
	) -> io::Result<bool> {
		if Self::file_id(left)? != Self::file_id(right)? {
			return Ok(false);
		}

		let mut info = FILE_STANDARD_INFO::default();
		bool_ok(unsafe {
			GetFileInformationByHandleEx(
				left.as_raw_handle() as HANDLE,
				FileStandardInfo,
				(&raw mut info).cast(),
				size_of::<FILE_STANDARD_INFO>() as u32,
			)
		})?;

		Ok(info.NumberOfLinks == 1 || Self::same_entry_path(a, b)?)
	}

	pub(crate) fn open(path: &Path, flags: u32) -> io::Result<File> {
		OpenOptions::new().access_mode(0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS | flags).open(path)
	}

	fn file_id(file: &File) -> io::Result<(u64, u128)> {
		let mut info = FILE_ID_INFO::default();

		match bool_ok(unsafe {
			GetFileInformationByHandleEx(
				file.as_raw_handle() as HANDLE,
				FileIdInfo,
				(&raw mut info).cast(),
				size_of::<FILE_ID_INFO>() as u32,
			)
		}) {
			Ok(()) => Ok((info.VolumeSerialNumber, u128::from_le_bytes(info.FileId.Identifier))),
			Err(e) if let Some(code) = e.raw_os_error() => match code as u32 {
				// `FILE_ID_128` is unsupported on FAT32/exFAT; the 64-bit file index identifies the file there.
				ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED => Self::file_id_fallback(file),
				_ => Err(e),
			},
			Err(e) => Err(e),
		}
	}

	fn file_id_fallback(file: &File) -> io::Result<(u64, u128)> {
		let mut info = BY_HANDLE_FILE_INFORMATION::default();
		bool_ok(unsafe {
			GetFileInformationByHandle(file.as_raw_handle() as HANDLE, (&raw mut info).cast())
		})?;

		let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
		Ok((u64::from(info.dwVolumeSerialNumber), u128::from(index)))
	}
}

use std::{cell::LazyCell, fs::{File, OpenOptions}, io::{self, ErrorKind}, os::windows::{fs::OpenOptionsExt, io::AsRawHandle}, path::Path};

use windows_sys::Win32::{Foundation::{ERROR_INVALID_PARAMETER, ERROR_NOT_SUPPORTED, HANDLE}, Storage::FileSystem::{BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_ID_INFO, FILE_STANDARD_INFO, FileIdInfo, FileStandardInfo, GetFileInformationByHandle, GetFileInformationByHandleEx}};
use yazi_macro::ok_or_not_found;
use yazi_shim::{bool_ok, fs::Error as FsError};

use super::{Identity, Sameness};

impl Identity {
	pub(crate) fn same_entry_any<'a, I>(a: &Path, paths: I) -> io::Result<Sameness>
	where
		I: IntoIterator<Item = &'a Path>,
	{
		let mut result = None;
		let left = Self::open(a, FILE_FLAG_OPEN_REPARSE_POINT)?;
		let same_id = Self::id_matcher(&left);

		for b in paths {
			let right = ok_or_not_found!(Self::open(b, FILE_FLAG_OPEN_REPARSE_POINT), e => {
				result.get_or_insert(Err(e));
				continue;
			});

			result = Some(Ok(Sameness::Different));
			if same_id(&right)? && Self::same_entry_path(a, b)? {
				return Ok(Sameness::Same);
			}
		}

		result.unwrap_or(Ok(Sameness::Different))
	}

	pub(crate) fn same_file_impl(a: &Path, b: &Path) -> io::Result<Sameness> {
		let left = Self::open(a, 0)?;
		let right = Self::open(b, 0)?;

		Ok(Self::id_matcher(&left)(&right)?.into())
	}

	pub(crate) fn same_symlink_target(a: &Path, b: &Path, right: &File) -> io::Result<bool> {
		Self::same_hardlink_target(a, b, &Self::open(a, 0)?, right)
	}

	pub(crate) fn same_hardlink_target(
		a: &Path,
		b: &Path,
		left: &File,
		right: &File,
	) -> io::Result<bool> {
		if !Self::id_matcher(left)(right)? {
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

	fn id_matcher(left: &File) -> impl Fn(&File) -> io::Result<bool> {
		let id = LazyCell::new(|| Self::file_id(left).map_err(FsError::from));
		let index = LazyCell::new(|| Self::file_index(left).map_err(FsError::from));

		move |right| {
			let ids = (id.clone()?, Self::file_id(right)?);
			if let (Some(a), Some(b)) = ids {
				return Ok(a == b);
			}

			// Distinct volumes suffice, otherwise both legacy indices must be usable.
			match (index.clone()?, Self::file_index(right)?) {
				((a, _), (b, _)) if a != b => Ok(false),
				((_, Some(a)), (_, Some(b))) if ids == (None, None) => Ok(a == b),
				_ => Err(io::Error::new(ErrorKind::Unsupported, "Cannot determine identity")),
			}
		}
	}

	fn file_id(file: &File) -> io::Result<Option<(u64, [u8; 16])>> {
		let mut info = FILE_ID_INFO::default();
		let Err(e) = bool_ok(unsafe {
			GetFileInformationByHandleEx(
				file.as_raw_handle() as HANDLE,
				FileIdInfo,
				(&raw mut info).cast(),
				size_of::<FILE_ID_INFO>() as u32,
			)
		}) else {
			return Ok(Some((info.VolumeSerialNumber, info.FileId.Identifier)));
		};

		if let Some(ERROR_INVALID_PARAMETER | ERROR_NOT_SUPPORTED) = e.raw_os_error().map(|n| n as _) {
			Ok(None)
		} else {
			Err(e)
		}
	}

	fn file_index(file: &File) -> io::Result<(u32, Option<u64>)> {
		let mut info = BY_HANDLE_FILE_INFORMATION::default();
		bool_ok(unsafe { GetFileInformationByHandle(file.as_raw_handle() as HANDLE, &raw mut info) })?;

		let index = ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64;
		Ok((info.dwVolumeSerialNumber, (1..u64::MAX).contains(&index).then_some(index)))
	}
}

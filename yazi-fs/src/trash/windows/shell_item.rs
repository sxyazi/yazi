use std::{ffi::{OsStr, OsString, c_void}, io, mem, os::windows::ffi::OsStringExt, path::{Path, PathBuf}};

use windows::{Win32::{Foundation::*, Storage::EnhancedStorage::*, System::{Com::{StructuredStorage::PropVariantToBSTR, *}, SystemServices::*}, UI::Shell::*}, core::{ComObject, Interface, PCWSTR}};
use yazi_shim::ToWide;

use super::{super::{TrashEntry, TrashId, TrashStat}, RecycleSink, trash::{error, operate, time}};
use crate::stat::Stat;

pub(super) struct ShellItem(pub(super) IShellItem);

impl ShellItem {
	pub(super) fn new(name: impl AsRef<OsStr>) -> io::Result<Self> {
		let name = name.as_ref().to_wide();
		unsafe { SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None) }.map(Self).map_err(error)
	}

	pub(super) fn root() -> io::Result<Self> {
		unsafe { SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None) }
			.map(Self)
			.map_err(error)
	}

	pub(super) fn top(name: &Path) -> io::Result<Self> { Self::root()?.resolve(name) }

	pub(super) fn resolve(self, path: &Path) -> io::Result<Self> {
		let name = path.to_wide();
		unsafe { SHCreateItemFromRelativeName(&self.0, PCWSTR(name.as_ptr()), None) }
			.map(Self)
			.map_err(error)
	}

	pub(super) fn children(&self) -> io::Result<Vec<Self>> {
		let items: IEnumShellItems =
			unsafe { self.0.BindToHandler(None, &BHID_EnumItems).map_err(error)? };

		let mut result = Vec::new();
		loop {
			let mut fetched = 0;
			let mut next = [None];
			unsafe { items.Next(&mut next, Some(&mut fetched)).map_err(error)? };
			if fetched == 0 {
				break;
			} else if let Some(item) = next[0].take() {
				result.push(Self(item));
			}
		}
		Ok(result)
	}

	pub(super) fn is_empty(&self) -> io::Result<bool> {
		let items: IEnumShellItems =
			unsafe { self.0.BindToHandler(None, &BHID_EnumItems).map_err(error)? };

		let mut fetched = 0;
		let mut next = [None];
		unsafe { items.Next(&mut next, Some(&mut fetched)) }.map_err(error)?;

		Ok(fetched == 0)
	}

	pub(super) fn stat(&self) -> io::Result<Stat> {
		if let Ok(backing) = self.display_name(SIGDN_FILESYSPATH).map(PathBuf::from) {
			let name = backing.file_name().unwrap_or_default();
			match Stat::from_trash(&backing, name) {
				Ok((stat, _)) => return Ok(stat),
				Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(e),
				Err(_) => {}
			}
		}

		let item: IShellItem2 = self.0.cast().map_err(error)?;
		let is_dir = unsafe { self.0.GetAttributes(SFGAO_FOLDER) }.map_err(error)? == SFGAO_FOLDER;

		let mut stat = Stat::from_mold(is_dir);
		stat.len = unsafe { item.GetUInt64(&PKEY_Size) }.unwrap_or_default();
		stat.mtime = unsafe { item.GetFileTime(&PKEY_DateModified) }.ok().and_then(time);
		Ok(stat)
	}

	pub(super) fn original(&self) -> io::Result<PathBuf> {
		let item: IShellItem2 = self.0.cast().map_err(error)?;
		let value = unsafe {
			item.GetProperty(&PROPERTYKEY { fmtid: PSGUID_DISPLACED, pid: PID_DISPLACED_FROM })
		}
		.map_err(error)?;

		let parent = unsafe { PropVariantToBSTR(&value) }.map_err(error)?;
		Ok(PathBuf::from(OsString::from_wide(&parent)).join(self.display_name(SIGDN_PARENTRELATIVE)?))
	}

	pub(super) fn entry(&self, id: TrashId, original: Option<PathBuf>) -> io::Result<TrashEntry> {
		let backing: PathBuf = self.display_name(SIGDN_FILESYSPATH)?.into();
		let added_at = if id.has_rel() {
			None
		} else {
			let key = PROPERTYKEY { fmtid: PSGUID_DISPLACED, pid: PID_DISPLACED_DATE };
			let item: windows::core::Result<IShellItem2> = self.0.cast();
			item.and_then(|item| unsafe { item.GetFileTime(&key) }).ok().and_then(time)
		};

		Ok(TrashEntry { id, original, backing, added_at })
	}

	pub(super) fn delete(&self) -> io::Result<()> {
		operate(FOF_NO_UI, |operation| unsafe { operation.DeleteItem(&self.0, None) })
	}

	pub(super) fn recycle(&self) -> io::Result<Self> {
		let sink = ComObject::new(RecycleSink::default());
		operate(
			FOF_NO_UI | FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE,
			|operation| unsafe {
				operation.DeleteItem(&self.0, sink.as_interface::<IFileOperationProgressSink>())
			},
		)?;

		let item = mem::replace(&mut *sink.0.lock(), Err(E_ABORT.into()));
		item.and_then(|item| item.resolve()).map(Self).map_err(error)
	}

	pub(super) fn display_name(&self, kind: SIGDN) -> io::Result<OsString> {
		unsafe {
			let name = self.0.GetDisplayName(kind).map_err(error)?;
			let result = OsString::from_wide(name.as_wide());
			CoTaskMemFree(Some(name.0.cast::<c_void>()));
			Ok(result)
		}
	}
}

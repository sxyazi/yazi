use std::{ffi::CString, io::{self, ErrorKind}, os::unix::ffi::OsStrExt, path::Path};

use chrono::{DateTime, Utc};
use yazi_shim::nonneg_ok;

pub fn added_time(path: &Path) -> io::Result<DateTime<Utc>> {
	#[repr(C, packed(4))]
	struct Added {
		len:  u32,
		time: libc::timespec,
	}

	let path = CString::new(path.as_os_str().as_bytes())?;
	let mut attrs = libc::attrlist {
		bitmapcount: libc::ATTR_BIT_MAP_COUNT,
		commonattr: libc::ATTR_CMN_ADDEDTIME,
		..Default::default()
	};

	let mut added = Added { len: 0, time: Default::default() };
	nonneg_ok(unsafe {
		libc::getattrlist(
			path.as_ptr(),
			(&raw mut attrs).cast(),
			(&raw mut added).cast(),
			size_of::<Added>(),
			libc::FSOPT_NOFOLLOW as _,
		)
	})?;

	if added.len as usize != size_of::<Added>() {
		return Err(io::Error::new(ErrorKind::InvalidData, "unexpected added time attribute size"));
	}

	let (secs, nanos) = (added.time.tv_sec, added.time.tv_nsec);
	DateTime::from_timestamp(secs, nanos as u32)
		.filter(|_| secs >= 0 && (0..1_000_000_000).contains(&nanos))
		.ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "invalid added time"))
}

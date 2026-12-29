use std::{ffi::OsString, path::PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Partition {
	pub src:         OsString,
	pub dst:         Option<PathBuf>,
	#[cfg(unix)]
	pub(crate) rdev: Option<u64>,
	pub label:       Option<OsString>,
	pub fstype:      Option<OsString>,
	pub capacity:    u64,
	pub external:    Option<bool>,
	pub removable:   Option<bool>,
}

impl Partition {
	// Match mount types that do not update directory mtime on changes,
	// and should be refreshed frequently.
	#[cfg(any(target_os = "linux", target_os = "macos"))]
	pub(crate) fn timeless(&self) -> bool {
		let b: &[u8] = self.fstype.as_ref().map_or(b"", |s| s.as_encoded_bytes());
		matches!(b, b"exfat")
	}

	// Match mount types that do not reliably emit change notifications,
	// and should be polled for changes.
	#[cfg(any(target_os = "linux", target_os = "macos"))]
	pub(crate) fn soundless(&self) -> bool {
		let b: &[u8] = self.fstype.as_ref().map_or(b"", |s| s.as_encoded_bytes());
		matches!(b, b"fuse.rclone" | b"nfs4")
	}

	#[rustfmt::skip]
	pub fn systemic(&self) -> bool {
		let _b: &[u8] = self.fstype.as_ref().map_or(b"", |s| s.as_encoded_bytes());
		#[cfg(target_os = "linux")]
		{
			matches!(_b, b"autofs" | b"binfmt_misc" | b"bpf" | b"cgroup2" | b"configfs" | b"debugfs" | b"devpts" | b"devtmpfs" | b"fuse.gvfsd-fuse" | b"fusectl" | b"hugetlbfs" | b"mqueue" | b"proc" | b"pstore" | b"ramfs" | b"securityfs" | b"sysfs" | b"tmpfs" | b"tracefs")
		}
		#[cfg(target_os = "macos")]
		{
			_b.is_empty()
		}
		#[cfg(windows)]
		{
			_b.is_empty() || _b.eq_ignore_ascii_case(b"raw")
		}
		#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
		{
			false
		}
	}
}

impl Partition {
	#[cfg(any(target_os = "linux", target_os = "macos"))]
	pub(super) fn new(name: impl AsRef<std::ffi::OsStr>) -> Self {
		Self { src: std::path::Path::new("/dev/").join(name.as_ref()).into(), ..Default::default() }
	}

	#[cfg(target_os = "linux")]
	pub(super) fn dev_name(&self, full: bool) -> Option<&std::ffi::OsStr> {
		use std::os::unix::ffi::OsStrExt;

		use bstr::ByteSlice;

		let s = std::path::Path::new(&self.src).strip_prefix("/dev/").ok()?.as_os_str();
		if full {
			return Some(s);
		}

		let b = s.as_bytes();
		if b.len() < 3 {
			None
		} else if b.starts_with(b"sd") || b.starts_with(b"hd") || b.starts_with(b"vd") {
			Some(std::ffi::OsStr::from_bytes(&b[..3]))
		} else if b.starts_with(b"nvme") || b.starts_with(b"mmcblk") {
			let name = &b[..b.find_byte(b'p').unwrap_or(b.len())];
			Some(std::ffi::OsStr::from_bytes(name))
		} else {
			None
		}
	}
}

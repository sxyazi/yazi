use std::{fs::{File, Metadata, Permissions}, io::{self, ErrorKind}, os::unix::fs::{MetadataExt, PermissionsExt}};

use yazi_shim::tokio::SenderExt;

use super::Copier;

impl Copier {
	pub(super) fn perm(&self, src: u32) -> u32 {
		// Keep read/write/execute permissions and sticky; clear setuid, setgid, and filetype bits.
		self.attrs.mode.map_or(src, |m| m.bits() as _) & 0o1777
	}

	pub(super) fn file_meta(file: &File) -> io::Result<Metadata> {
		let meta = file.metadata()?;

		if !meta.is_file() {
			return Err(io::Error::new(ErrorKind::InvalidInput, "File is not a regular file"));
		}

		Ok(meta)
	}

	pub(super) fn ensure_distinct(src: &Metadata, dist: &File) -> io::Result<Metadata> {
		let dist = Self::file_meta(dist)?;

		if src.ino() == dist.ino() && src.dev() == dist.dev() {
			Err(io::Error::new(ErrorKind::InvalidInput, "Cannot copy a file onto itself"))
		} else {
			Ok(dist)
		}
	}

	pub(super) fn skip_attrs(error: io::Error) -> io::Result<()> {
		match error.kind() {
			ErrorKind::PermissionDenied | ErrorKind::Unsupported => Ok(()),
			_ => Err(error),
		}
	}

	pub(super) fn apply_perms<F>(&self, src: u32, cur: Option<u32>, set: F) -> io::Result<()>
	where
		F: FnOnce(Permissions) -> io::Result<()>,
	{
		let src = self.perm(src);
		if cur.is_some_and(|m| m & 0o7777 == src) {
			return Ok(());
		}

		self.tx.ensure_open()?;
		set(Permissions::from_mode(src)).or_else(Self::skip_attrs)
	}

	pub(super) fn apply_times(&self, file: &File) -> io::Result<()> {
		if let Ok(times) = self.attrs.try_into() {
			file.set_times(times).ok();
		}

		Ok(())
	}
}

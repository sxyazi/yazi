use std::{fs::{Metadata, canonicalize, metadata, symlink_metadata}, io, os::unix::fs::MetadataExt, path::Path};

use yazi_macro::ok_or_not_found;

use super::{Identity, Sameness};

impl Identity {
	pub(crate) fn same_entry_any<'a, I>(a: &Path, paths: I) -> io::Result<Sameness>
	where
		I: IntoIterator<Item = &'a Path>,
	{
		let mut result = None;
		let mut resolved = None;
		let left = symlink_metadata(a)?;

		for b in paths {
			let right = ok_or_not_found!(symlink_metadata(b), e => {
				result.get_or_insert(Err(e));
				continue;
			});

			result = Some(Ok(Sameness::Different));
			if left.ino() != right.ino() || left.dev() != right.dev() {
				continue;
			}

			let same = if right.is_symlink() {
				Self::same_entry_path(a, b)?
			} else {
				if resolved.is_none() {
					resolved = Some(canonicalize(a)?);
				}
				canonicalize(b)? == resolved.as_deref().unwrap()
			};

			if same {
				return Ok(Sameness::Same);
			}
		}

		result.unwrap_or(Ok(Sameness::Different))
	}

	pub(crate) fn same_file_impl(a: &Path, b: &Path) -> io::Result<Sameness> {
		let (left, right) = (metadata(a)?, metadata(b)?);

		Ok((left.ino() == right.ino() && left.dev() == right.dev()).into())
	}

	pub(crate) fn same_symlink_target(a: &Path, b: &Path, right: &Metadata) -> io::Result<bool> {
		let left = metadata(a)?;

		Ok(
			left.ino() == right.ino()
				&& left.dev() == right.dev()
				&& (left.nlink() == 1 || Self::same_entry_path(a, b)?),
		)
	}

	pub(crate) fn same_hardlink_target(
		a: &Path,
		b: &Path,
		left: &Metadata,
		right: &Metadata,
	) -> io::Result<bool> {
		Ok(
			left.ino() == right.ino()
				&& left.dev() == right.dev()
				&& (left.nlink() == 1 || Self::same_entry_path(a, b)?),
		)
	}
}

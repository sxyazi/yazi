use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use ashpd::{FilePath, PortalError, desktop::file_chooser::SelectedFiles};
use bstr::ByteSlice;
use url::Url;
use yazi_fs::lexists;
use yazi_shared::url::UrlCow;
use yazi_shim::{OsStrExt2, bytes::BytesExt, indexmap::IndexSet};

#[derive(strum::Display)]
pub(super) enum ChooserMode<'a> {
	File,
	Files,
	Directory,
	Directories,
	#[strum(to_string = "Save:{0}")]
	Save(&'a str),
	SaveMany(&'a [FilePath]),
}

impl ChooserMode<'_> {
	pub(super) async fn encode_selection(self, bytes: &[u8]) -> Result<SelectedFiles> {
		let paths = self.decode_paths(bytes)?;
		match self {
			Self::SaveMany(files) => Self::encode_save_paths(&paths[0], files).await,
			_ => Self::encode_uris(paths),
		}
	}

	fn encode_uris(paths: impl IntoIterator<Item = PathBuf>) -> Result<SelectedFiles> {
		paths.into_iter().try_fold(SelectedFiles::default(), |result, path| {
			let uri = Url::from_file_path(path).ok().context("Invalid file path")?;
			Ok(result.uri(uri.as_str().parse()?))
		})
	}

	async fn encode_save_paths(folder: &Path, files: &[FilePath]) -> Result<SelectedFiles> {
		let mut paths: IndexSet<_> =
			IndexSet::with_capacity_and_hasher(files.len(), Default::default());

		for file in files {
			let name = file.as_ref();
			ensure!(name.as_os_str().is_filename(), "Invalid file name");

			let mut path = folder.join(name);
			let mut i = 0;
			while paths.contains(&path) || lexists(&path).await? {
				i += 1;
				path.set_file_name(name);
				path.as_mut_os_string().push(format!(" ({i})"));
			}
			paths.insert(path);
		}

		Self::encode_uris(paths)
	}

	fn decode_paths(&self, bytes: &[u8]) -> Result<Vec<PathBuf>> {
		let Some(bytes) = bytes.non_empty() else {
			return Err(PortalError::Cancelled("Selection cancelled".into()).into());
		};

		bytes.split_str(b"\0").take(self.limit()).map(Self::decode_path).collect()
	}

	fn decode_path(item: &[u8]) -> Result<PathBuf> {
		UrlCow::try_from(item)?
			.into_owned()
			.into_local()
			.filter(|p| p.is_absolute())
			.context("Expected an absolute local path")
	}

	fn limit(&self) -> usize {
		if matches!(self, Self::Files | Self::Directories) { usize::MAX } else { 1 }
	}
}

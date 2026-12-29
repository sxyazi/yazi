use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use yazi_fs::engine::{Engine, local::Local};
use yazi_macro::outln;
use yazi_vfs::maybe_exists;

use super::Dependency;
use crate::shared::copy_and_seal;

impl Dependency {
	pub(super) async fn deploy(&mut self, discard: bool) -> Result<()> {
		let from = self.local().join(&self.child);

		self.header("Deploying package `{name}`")?;
		self.is_flavor = maybe_exists(&from.join("flavor.toml")).await;
		let files =
			if self.is_flavor { Self::flavor_files() } else { Self::plugin_files(&from).await? };

		let to = self.target();
		let exists = maybe_exists(&to).await;
		if exists && !discard {
			self.hash_check().await?;
		}

		Local::regular(&to).create_dir_all().await?;
		self.delete_assets().await?;

		let res1 = Self::deploy_assets(from.join("assets"), to.join("assets")).await;
		let res2 = Self::deploy_sources(&from, &to, files).await;
		if !exists && (res2.is_err() || res1.is_err()) {
			self.delete_assets().await?;
			self.delete_sources().await?;
		} else if exists && (res2.is_err() || res1.is_err()) {
			self.hash = self.hash().await?;
		}

		Local::regular(&to).remove_dir_clean().await.ok();
		res2?;
		res1?;

		self.hash = self.hash().await?;
		outln!("Done!")?;

		Ok(())
	}

	async fn deploy_assets(from: PathBuf, to: PathBuf) -> Result<()> {
		match tokio::fs::read_dir(&from).await {
			Ok(mut it) => {
				Local::regular(&to).create_dir_all().await?;
				while let Some(dent) = it.next_entry().await? {
					let (src, dst) = (dent.path(), to.join(dent.file_name()));
					copy_and_seal(&src, &dst).await.with_context(|| {
						format!("failed to copy `{}` to `{}`", src.display(), dst.display())
					})?;
				}
			}
			Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
			Err(e) => Err(e).context(format!("failed to read `{}`", from.display()))?,
		}
		Ok(())
	}

	async fn deploy_sources(from: &Path, to: &Path, files: Vec<String>) -> Result<()> {
		for file in files {
			let (from, to) = (from.join(&file), to.join(&file));
			copy_and_seal(&from, &to)
				.await
				.with_context(|| format!("failed to copy `{}` to `{}`", from.display(), to.display()))?;
		}
		Ok(())
	}
}

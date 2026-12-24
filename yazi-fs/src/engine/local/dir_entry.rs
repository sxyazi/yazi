use std::{io, sync::Arc};

use yazi_shared::{path::PathBufDyn, strand::StrandCow, url::{UrlBuf, UrlLike}};

use crate::{engine::FileHolder, file::{File, FileExtra}, stat::{Stat, StatType}};

pub struct DirEntry {
	pub(super) dir:  Arc<UrlBuf>,
	pub(super) dent: tokio::fs::DirEntry,
}

impl FileHolder for DirEntry {
	async fn file(&self) -> io::Result<File> {
		let lstat = self.lstat().await?;
		let url = self.url();

		let (mut followed, mut link_to) = (None, None);
		if lstat.is_link() {
			let path = url.as_local().expect("local entry path");
			let name = path.file_name().unwrap_or_default();
			followed = tokio::fs::metadata(path).await.ok().map(|m| Stat::new(name, m));
			link_to = tokio::fs::read_link(path).await.ok();
		}

		Ok(File {
			url,
			stat: lstat.follow(followed),
			extra: FileExtra::new(lstat).with_link_to(link_to),
		})
	}

	async fn file_type(&self) -> io::Result<StatType> { self.dent.file_type().await.map(Into::into) }

	async fn lstat(&self) -> io::Result<Stat> {
		let meta = self.dent.metadata().await?;

		Ok(Stat::new(self.name(), meta)) // TODO: use `file_name_os_str` when stabilized
	}

	fn name(&self) -> StrandCow<'_> { self.dent.file_name().into() }

	fn path(&self) -> PathBufDyn { self.dent.path().into() }

	fn url(&self) -> UrlBuf {
		self.dir.try_join(self.name()).expect("entry name is a valid component of the local URL")
	}
}

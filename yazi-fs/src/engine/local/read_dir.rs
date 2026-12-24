use std::{io, sync::Arc};

use yazi_shared::url::UrlBuf;

use super::DirEntry;
use crate::engine::DirReader;

pub struct ReadDir {
	pub(super) dir:    Arc<UrlBuf>,
	pub(super) reader: tokio::fs::ReadDir,
}

impl DirReader for ReadDir {
	type Entry = DirEntry;

	async fn next(&mut self) -> io::Result<Option<Self::Entry>> {
		Ok(self.reader.next_entry().await?.map(|dent| DirEntry { dir: self.dir.clone(), dent }))
	}
}

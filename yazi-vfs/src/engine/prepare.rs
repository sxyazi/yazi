use std::io;

use yazi_fs::stat::Stat;
use yazi_shared::url::{AsUrl, UrlBuf};

use super::engine;
use crate::{unique_dir, unique_file_with};

pub struct Prepare;

impl Prepare {
	pub async fn prepare<U>(to: U, stat: Stat, force: bool) -> io::Result<UrlBuf>
	where
		U: AsUrl,
	{
		let to = to.as_url().to_owned();
		if force {
			return Ok(to);
		}

		Self::unique(to, stat.is_dir()).await
	}

	async fn unique(url: UrlBuf, is_dir: bool) -> io::Result<UrlBuf> {
		if is_dir {
			unique_dir(url).await
		} else {
			unique_file_with(url, async |u| engine::create_file_new(u).await).await.map(|(u, _)| u)
		}
	}
}

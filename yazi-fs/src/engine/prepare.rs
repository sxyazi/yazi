use std::{fs::OpenOptions, io::{self, ErrorKind}};

use tokio::task::spawn_blocking;
use yazi_shared::url::{AsUrl, UrlBuf, UrlLike};

use crate::{stat::Stat, unique_dir, unique_file};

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

		spawn_blocking(move || Self::unique(to, stat.is_dir())).await?
	}

	fn unique(url: UrlBuf, is_dir: bool) -> io::Result<UrlBuf> {
		let spec = url.spec();
		let path = url.into_local().ok_or(ErrorKind::InvalidInput)?;

		let uni = if is_dir {
			unique_dir(path)?
		} else {
			unique_file(path, &OpenOptions::new().write(true)).map(|(p, _)| p)?
		};

		UrlBuf::try_from((spec, uni.into())).map_err(io::Error::other)
	}
}

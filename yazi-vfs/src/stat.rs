use std::io;

use yazi_fs::{engine::FileHolder, stat::Stat};
use yazi_macro::ok_or_not_found;
use yazi_shared::url::AsUrl;

use crate::engine::{self, DirEntry};

pub trait VfsStat: Sized {
	fn from_url(url: impl AsUrl) -> impl Future<Output = io::Result<Self>>;

	fn from_dent<U>(
		url: U,
		dent: Option<&DirEntry>,
		follow: bool,
	) -> impl Future<Output = io::Result<Self>>
	where
		U: AsUrl;

	fn from_follow<U>(url: U, lstat: Self) -> impl Future<Output = io::Result<Self>>
	where
		U: AsUrl;
}

impl VfsStat for Stat {
	#[inline]
	async fn from_url(url: impl AsUrl) -> io::Result<Self> { Self::from_dent(url, None, true).await }

	async fn from_dent<U>(url: U, dent: Option<&DirEntry>, follow: bool) -> io::Result<Self>
	where
		U: AsUrl,
	{
		let lstat =
			if let Some(dent) = dent { dent.lstat().await? } else { engine::lstat(&url).await? };

		if follow { Self::from_follow(url, lstat).await } else { Ok(lstat) }
	}

	async fn from_follow<U>(url: U, lstat: Self) -> io::Result<Self>
	where
		U: AsUrl,
	{
		let url = url.as_url();
		let followed =
			if lstat.is_link() { ok_or_not_found!(engine::stat(url).await.map(Some)) } else { None };

		Ok(lstat.follow(followed))
	}
}

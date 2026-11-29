use std::io::{self, ErrorKind};

use yazi_macro::ok_or_not_found;
use yazi_shared::{path::PathLike, url::{UrlCow, UrlLike}};

use super::engine;

pub struct Resolver<'a> {
	url: UrlCow<'a>,
}

impl<'a> Resolver<'a> {
	pub fn new(url: impl Into<UrlCow<'a>>) -> Self { Self { url: url.into() } }

	/// Follows final symlinks, allowing a missing target.
	pub async fn resolve(mut self) -> io::Result<UrlCow<'a>> {
		loop {
			if let Some(u) = ok_or_not_found!(engine::canonicalize(&self.url).await.map(Some)) {
				return Ok(u.into());
			}

			let target = ok_or_not_found!(engine::read_link(&self.url).await, return Ok(self.url));
			if target.is_absolute() {
				self.url = self.url.try_join(target)?.into();
			} else {
				let parent = self.url.parent().ok_or(ErrorKind::InvalidInput)?.try_join(".")?;
				self.url = engine::canonicalize(parent).await?.try_join(target)?.into();
			}
		}
	}
}

use std::{hash::Hash, path::Path};

use yazi_shared::url::{AsUrl, Url, UrlCow, UrlLike};

use crate::local::Local;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Watchee<'a> {
	Local(UrlCow<'a>, bool),
	Virtual(UrlCow<'a>),
}

impl AsUrl for Watchee<'_> {
	fn as_url(&self) -> Url<'_> {
		match self {
			Self::Local(url, _) => url.as_url(),
			Self::Virtual(url) => url.as_url(),
		}
	}
}

impl<'a> Watchee<'a> {
	pub(super) fn as_local(&self) -> Option<(&Path, bool)> {
		match self {
			Self::Local(url, alt) => Some((url.as_local()?, *alt)),
			Self::Virtual(_) => None,
		}
	}

	pub(super) async fn new<U>(url: U) -> Self
	where
		U: Into<UrlCow<'a>>,
	{
		let url = url.into();
		if let Some(path) = url.as_local() {
			let b = Local::soundless(path).await;
			Self::Local(url, b)
		} else {
			Self::Virtual(url)
		}
	}
}

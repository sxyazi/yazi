use yazi_shared::{auth::Scheme, url::{AsUrl, Url, UrlBuf}};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum CmpKey {
	Authorities(Scheme),
	Directory(UrlBuf),
	DirectoryWithSchemes(UrlBuf),
	DirectoryWithUsers(UrlBuf),
}

impl CmpKey {
	pub fn parent(&self) -> Option<Url<'_>> {
		match self {
			Self::Authorities(_) => None,
			Self::Directory(u) | Self::DirectoryWithSchemes(u) | Self::DirectoryWithUsers(u) => {
				Some(u.as_url())
			}
		}
	}
}

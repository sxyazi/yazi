use yazi_shared::{auth::Scheme, url::UrlBuf};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum CmpKey {
	Authorities(Scheme),
	Directory(UrlBuf),
	DirectoryWithSchemes(UrlBuf),
}

impl CmpKey {
	pub fn parent(&self) -> Option<&UrlBuf> {
		match self {
			Self::Authorities(_) => None,
			Self::Directory(u) | Self::DirectoryWithSchemes(u) => Some(u),
		}
	}
}

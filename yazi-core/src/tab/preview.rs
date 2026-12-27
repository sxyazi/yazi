use yazi_fs::file::File;
use yazi_shared::{scope::Scope, url::{AsUrl, UrlBuf}};

use super::{PreviewLock, PreviewSig};

pub struct Preview {
	pub lock:        Option<PreviewLock>,
	pub skip:        usize,
	pub folder_lock: Option<UrlBuf>,

	pub sig:   Option<PreviewSig>,
	pub scope: Scope,
}

impl Preview {
	pub fn new(parent: &Scope) -> Self {
		Self {
			lock:        None,
			skip:        0,
			folder_lock: None,

			sig:   None,
			scope: parent.child(),
		}
	}

	pub fn same_url(&self, url: impl AsUrl) -> bool { self.sig.is_some_and(|sig| sig.same_url(url)) }

	pub fn same_folder(&self, url: impl AsUrl) -> bool {
		self.folder_lock.as_ref().is_some_and(|u| *u == url.as_url())
	}

	pub fn same_file(&self, file: &File, mime: &str) -> bool {
		self.sig.is_some_and(|sig| sig.same_file(file, mime))
	}

	pub(super) fn same_job(&self, sig: PreviewSig) -> bool {
		self.sig == Some(sig) && !self.scope.is_cancelled()
	}
}

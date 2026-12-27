use yazi_config::plugin::SpotterArc;
use yazi_shared::{scope::{Scope, ScopeLike}, url::{AsUrl, Url, UrlBuf}};

use crate::spot::{SpotLock, SpotSig};

pub struct Spot {
	pub targets:        Vec<UrlBuf>,
	pub(super) spotter: Option<SpotterArc>,
	pub lock:           Option<SpotLock>,
	pub skip:           usize,

	pub sig:   SpotSig,
	pub scope: Scope,
}

impl Spot {
	pub fn new(parent: &Scope) -> Self {
		Self {
			targets: vec![],
			spotter: None,
			lock:    None,
			skip:    0,

			sig:   Default::default(),
			scope: parent.child(),
		}
	}

	pub fn visible(&self) -> bool { self.lock.is_some() }

	pub fn url(&self) -> Option<Url<'_>> {
		let [url] = self.targets.as_slice() else { return None };
		Some(url.as_url())
	}

	pub(super) fn same_job(&self, sig: SpotSig) -> bool { self.sig == sig }
}

impl ScopeLike for Spot {
	fn scope(&self) -> &Scope { &self.scope }
}

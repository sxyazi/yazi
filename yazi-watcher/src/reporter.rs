use tokio::sync::mpsc;
use yazi_shared::url::{AsUrl, Url, UrlBuf, UrlCow, UrlLike};

use crate::{Refresher, WATCHED, local::LINKED, r#virtual::VirtualReport};

#[derive(Clone)]
pub(crate) struct Reporter {
	pub(super) local_tx:   mpsc::UnboundedSender<UrlBuf>,
	pub(super) virtual_tx: mpsc::UnboundedSender<VirtualReport>,
	pub(super) refresher:  Refresher,
}

impl Reporter {
	pub(crate) fn report<'a, I>(&self, urls: I)
	where
		I: IntoIterator,
		I::Item: Into<UrlCow<'a>>,
	{
		for url in urls.into_iter().map(Into::into) {
			if url.is_regular() {
				self.report_local(url);
			} else {
				self.report_virtual(url);
			}
		}
	}

	pub(super) fn recheck(&self, url: impl AsUrl) { self.refresher.recheck(url.as_url()); }

	fn report_local(&self, url: UrlCow) {
		let Some((trail, _)) = url.pair() else { return };

		// Match `Linked::sync`'s lock order to avoid deadlocks.
		let watched = WATCHED.read();

		// FIXME: LINKED should return Url instead of Path
		let linked = LINKED.read();
		let linked = linked.from_dir(trail).map(Url::regular);

		for trail in [trail].into_iter().chain(linked) {
			if watched.contains_url(trail) {
				self.local_tx.send(url.to_owned()).ok();
				if Self::reportable(trail) {
					self.local_tx.send(trail.to_owned()).ok();
				}
			}

			if url.urn().ext().is_some_and(|e| e == "yazitmp") {
				continue;
			}

			// Virtual caches
			let Some(dir) = watched.find_by_cache(trail.loc()) else { continue };
			let Some(key) = url.name() else { continue };
			self.virtual_tx.send(VirtualReport::Cache(dir, key.to_owned())).ok();
		}
	}

	fn report_virtual(&self, url: UrlCow) {
		let Some((trail, _)) = url.pair() else { return };
		if !Self::reportable(url.as_url()) || !WATCHED.read().contains_url(trail) {
			return;
		}

		if Self::reportable(trail) {
			self.virtual_tx.send(VirtualReport::Url(trail.to_owned())).ok();
		}
		self.virtual_tx.send(VirtualReport::Url(url.into_owned())).ok();
	}

	pub(super) fn reportable(url: Url<'_>) -> bool {
		url.parent().is_some_and(|parent| url.auth().same_namespace(parent.auth()))
	}
}

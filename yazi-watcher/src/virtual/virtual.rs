use std::{io, time::Duration};

use hashbrown::{HashMap, HashSet};
use notify::Result;
use tokio::{pin, sync::mpsc::UnboundedReceiver};
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};
use yazi_binding::time::Time;
use yazi_shared::{strand::StrandBuf, url::{AsUrl, UrlBuf, UrlLike}};
use yazi_vfs::{Stamp, engine};

use crate::{MgrProxy, Refresher, Reporter, WATCHER, Watchee, patch::Patches};

pub(crate) struct Virtual;

#[derive(Hash, PartialEq, Eq)]
pub(crate) enum VirtualReport {
	Url(UrlBuf),
	Cache(UrlBuf, StrandBuf),
}

impl Virtual {
	pub(crate) fn serve(rx: UnboundedReceiver<VirtualReport>, reporter: Reporter) -> Self {
		tokio::spawn(Self::changed(rx, reporter.refresher));

		Self
	}

	pub(crate) fn watch(&mut self, _watchee: &Watchee) -> Result<()> { Ok(()) }

	pub(crate) fn unwatch(&mut self, _watchee: &Watchee) -> Result<()> { Ok(()) }

	pub(crate) fn sync(&mut self) {}

	pub(crate) fn on_watch(&mut self, _url: impl AsUrl) {}

	async fn changed(rx: UnboundedReceiver<VirtualReport>, refresher: Refresher) {
		let rx = UnboundedReceiverStream::new(rx).chunks_timeout(1000, Duration::from_millis(250));
		pin!(rx);

		while let Some(chunk) = rx.next().await {
			let reports: HashSet<_> = chunk.into_iter().collect();

			let mut urls = HashMap::with_capacity(reports.len());
			for report in reports {
				match report {
					VirtualReport::Url(url) => _ = urls.entry(url).or_insert(false),
					VirtualReport::Cache(dir, key) if let Ok(file) = Stamp::resolve(&dir, &key).await => {
						urls.insert(file, true);
						if Reporter::reportable(dir.as_url()) {
							urls.entry(dir).or_insert(false);
						}
					}
					VirtualReport::Cache(..) => {}
				}
			}

			let _permit = WATCHER.acquire().await.unwrap();

			let mut patches = Patches::default();
			let mut ups = Vec::new();

			for (url, upload) in urls {
				let Some((trail, key)) = url.pair() else { continue };

				let mut file = match engine::file(&url).await {
					Ok(file) => file,
					Err(e) if e.kind() == io::ErrorKind::NotFound => {
						patches.delete(trail, key);
						continue;
					}
					Err(e) => {
						yazi_macro::debug!("Failed to update {url}: {e:?}");
						continue;
					}
				};

				let upload = upload && file.is_file();
				if upload {
					file.stat.ctime = Some(Time::now());
				}

				patches.upsert(trail, key, file);
				if upload {
					ups.push(url);
				}
			}

			refresher.patch(patches);
			if !ups.is_empty() {
				MgrProxy::upload(ups);
			}
		}
	}
}

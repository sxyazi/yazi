use std::{io::ErrorKind, path::Path, time::Duration};

use hashbrown::HashSet;
use notify::{PollWatcher, RecommendedWatcher, RecursiveMode, Result, Watcher};
use tokio::{pin, sync::mpsc::{self, UnboundedReceiver}};
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};
use yazi_fs::{casefold::Casefold, engine::{self, Engine}, mounts::PARTITIONS};
use yazi_macro::error;
use yazi_shared::url::{AsUrl, UrlBuf, UrlLike};
use yazi_vfs::maybe_exists;

use crate::{Refresher, Reporter, WATCHED, WATCHER, Watchee, local::{LINKED, Linked}, patch::Patches};

pub(crate) struct Local {
	primary:     Option<RecommendedWatcher>,
	alternative: PollWatcher,
	reporter:    Reporter,
}

impl Local {
	pub(crate) fn serve(rx: mpsc::UnboundedReceiver<UrlBuf>, reporter: Reporter) -> Self {
		tokio::spawn(Self::changed(rx, reporter.refresher.clone()));

		let reporter_ = reporter.clone();
		let config = notify::Config::default().with_poll_interval(Duration::from_secs(1));
		let handler = move |res: Result<notify::Event>| {
			if let Ok(event) = res
				&& !event.kind.is_access()
			{
				reporter_.report(event.paths);
			}
		};

		let primary = RecommendedWatcher::new(handler.clone(), config.clone());
		let alternative = PollWatcher::new(handler, config).unwrap();

		if let Err(e) = &primary {
			error!("Failed to initialize primary watcher: {e:?}");
		}

		Self { primary: primary.ok(), alternative, reporter }
	}

	pub(crate) fn watch(&mut self, watchee: &Watchee) -> Result<()> {
		let (path, alt) =
			watchee.as_local().ok_or_else(|| notify::Error::generic("Not a local watchee"))?;

		if let Some(primary) = self.primary.as_mut().filter(|_| !alt) {
			match primary.watch(path, RecursiveMode::NonRecursive) {
				Ok(()) => return Ok(()),
				Err(e) => yazi_macro::warn!("Failed to watch {path:?} with primary watcher: {e:?}"),
			}
		}

		yazi_macro::debug!("Watching {path:?} with alternative watcher");
		self.alternative.watch(path, RecursiveMode::NonRecursive)
	}

	pub(crate) fn unwatch(&mut self, watchee: &Watchee) -> Result<()> {
		let (path, alt) =
			watchee.as_local().ok_or_else(|| notify::Error::generic("Not a local watchee"))?;

		match self.alternative.unwatch(path) {
			Ok(()) => return Ok(()),
			Err(e) if matches!(e.kind, notify::ErrorKind::WatchNotFound) => {}
			Err(e) => return Err(e),
		}

		if let Some(primary) = self.primary.as_mut().filter(|_| !alt) {
			return match primary.unwatch(path) {
				Err(e) if matches!(e.kind, notify::ErrorKind::WatchNotFound) => Ok(()),
				r => r,
			};
		}

		Ok(())
	}

	pub(crate) async fn sync(&mut self) { Linked::sync(&LINKED, &WATCHED).await; }

	pub(crate) fn on_watch(&mut self, url: impl AsUrl) {
		if url.as_url().as_local().is_some() {
			self.reporter.recheck(url);
		}
	}

	pub(crate) async fn soundless(path: &Path) -> bool {
		if cfg!(target_os = "netbsd") || yazi_shared::in_wsl() {
			return true;
		}

		match engine::local::Local::regular(path).stat().await {
			Ok(stat) => PARTITIONS.read().soundless(stat),
			Err(_) => true,
		}
	}

	async fn changed(rx: UnboundedReceiver<UrlBuf>, refresher: Refresher) {
		// TODO: revert this once a new notification is implemented
		let rx = UnboundedReceiverStream::new(rx).chunks_timeout(1000, Duration::from_millis(250));
		pin!(rx);

		while let Some(chunk) = rx.next().await {
			let urls: HashSet<_> = chunk.into_iter().collect();

			let _permit = WATCHER.acquire().await.unwrap();
			let mut patches = Patches::default();

			for url in urls {
				let Some(path) = url.as_local() else { continue };
				let Some((trail, key)) = url.pair() else { continue };

				let file = match engine::local::Local::regular(path).file().await {
					Ok(file) => file,
					Err(e) if e.kind() == ErrorKind::NotFound => {
						patches.delete(trail, key);
						continue;
					}
					Err(e) => {
						error!("Failed to update {url}: {e:?}");
						continue;
					}
				};

				match Casefold::match_name_case(path).await {
					Ok(true) => patches.upsert(trail, key, file),
					Ok(false) => patches.delete(trail, key),
					Err(e) if e.kind() == ErrorKind::NotFound && !maybe_exists(&url).await => {
						patches.delete(trail, key);
					}
					Err(e) => error!("Failed to match filename case for {url}: {e:?}"),
				}
			}

			refresher.patch(patches);
		}
	}
}

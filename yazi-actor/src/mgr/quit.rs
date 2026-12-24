use std::time::Duration;

use anyhow::{Context, Result};
use futures::{StreamExt, TryStreamExt, stream};
use tokio::{select, time};
use yazi_config::popup::ConfirmCfg;
use yazi_core::{Ctx, app::QuitOpt};
use yazi_fs::files::Files;
use yazi_macro::{error, succ};
use yazi_parser::{app::QuitForm, spark::SparkKind};
use yazi_proxy::{AppProxy, ConfirmProxy};
use yazi_shared::{data::Data, url::UrlBuf};
use yazi_vfs::engine;

use crate::{Actor, act};

pub struct Quit;

impl Actor for Quit {
	type Form = QuitForm;

	const NAME: &str = "quit";

	fn act(cx: &mut Ctx, Self::Form { opt, .. }: Self::Form) -> Result<Data> {
		let ongoing = cx.tasks.scheduler.ongoing.clone();
		let (left, left_titles) = {
			let ongoing = ongoing.lock();
			(ongoing.len(), ongoing.values().take(11).map(|t| t.title.clone()).collect())
		};

		if left == 0 {
			return act!(app:quit, cx, opt);
		}

		tokio::spawn(async move {
			let mut i = 0;
			let token = ConfirmProxy::show_sync(ConfirmCfg::quit(left, left_titles));
			loop {
				select! {
					biased;
					b = token.future() => {
						if b {
							AppProxy::quit(opt);
						}
						return;
					}
					_ = time::sleep(Duration::from_millis(50)) => {
						i += 1;
						if i > 40 { break }
						else if ongoing.lock().is_empty() {
							AppProxy::quit(opt);
							return;
						}
					}
				}
			}

			if token.future().await {
				AppProxy::quit(opt);
			}
		});
		succ!();
	}

	fn hook(cx: &Ctx, _form: &Self::Form) -> Option<SparkKind> {
		cx.source().is_key().then_some(SparkKind::KeyQuit)
	}
}

impl Quit {
	pub(super) fn with_urls(urls: Vec<UrlBuf>) {
		tokio::spawn(async move {
			let it = stream::iter(urls)
				.map(|url| async move { engine::file(&url).await.context(url) })
				.buffered(3);

			match it.try_collect().await {
				Ok(files) => Self::with_files(files),
				Err(e) => error!("Cannot choose {e:#}"),
			}
		});
	}

	pub(super) fn with_files(files: Files) {
		if !files.is_empty() {
			AppProxy::quit(QuitOpt { selected: files, ..Default::default() });
		}
	}
}

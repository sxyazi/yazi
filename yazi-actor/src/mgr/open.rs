use anyhow::Result;
use futures::{StreamExt, stream};
use yazi_core::{Ctx, mgr::OpenDoOpt};
use yazi_fs::files::Files;
use yazi_macro::succ;
use yazi_parser::mgr::OpenForm;
use yazi_proxy::MgrProxy;
use yazi_shared::{data::Data, scope::ScopeLike, url::UrlBuf};
use yazi_vfs::engine;

use crate::{Actor, act, mgr::Quit};

pub struct Open;

impl Actor for Open {
	type Form = OpenForm;

	const NAME: &str = "open";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		let mut all = Files::default();
		if opt.targets.is_empty() {
			if !opt.hovered {
				act!(mgr:escape_visual, cx)?;
			}

			all.extend(cx.tab().target_files(opt.hovered).cloned());
			if all.is_empty() {
				succ!();
			}
		}

		if opt.should_choose() {
			succ!(if opt.targets.is_empty() {
				Quit::with_files(all)
			} else {
				Quit::with_urls(opt.targets)
			});
		}

		let (todo_urls, mut todo_files) = Self::missing(cx, &opt.targets, &all);
		all.reserve(todo_urls.len());

		let cwd = opt.cwd.unwrap_or_else(|| cx.cwd().to_owned());
		let scope = cx.tab().to_scope();
		let scheduler = cx.tasks.scheduler.clone();
		tokio::spawn(async move {
			let mut it = stream::iter(opt.targets).map(engine::file).buffered(3);
			for todo in todo_urls {
				let Some(Ok(file)) = it.next().await else { continue };
				if todo {
					todo_files.push(file.clone());
				}
				all.push(file);
			}

			if !all.is_empty() && scheduler.fetch_mimetype(todo_files, &scope).await {
				MgrProxy::open_do(OpenDoOpt { cwd, targets: all, interactive: opt.interactive });
			}
		});
		succ!();
	}
}

impl Open {
	fn missing(cx: &Ctx, urls: &[UrlBuf], files: &Files) -> (Vec<bool>, Files) {
		let mime = &cx.mgr.mimetype;
		let todo_urls = urls.iter().map(|u| !mime.contains(u)).collect();
		let todo_files = files.iter().filter(|f| !mime.contains(&f.url)).cloned().collect();

		(todo_urls, todo_files)
	}
}

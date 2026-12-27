use anyhow::Result;
use hashbrown::HashMap;
use yazi_core::Ctx;
use yazi_fs::files::Files;
use yazi_macro::{render, succ};
use yazi_parser::mgr::UpdateMimesForm;
use yazi_shared::{data::Data, pool::InternStr, url::{AsUrl, UrlCov}};
use yazi_watcher::local::LINKED;

use crate::{Actor, act};

pub struct UpdateMimes;

impl Actor for UpdateMimes {
	type Form = UpdateMimesForm;

	const NAME: &str = "update_mimes";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		let linked = LINKED.read();
		let updates = form
			.updates
			.into_iter()
			.filter(|(url, mime)| cx.mgr.mimetype.get(url) != Some(mime))
			.fold(HashMap::new(), |mut map, (u, m)| {
				for u in linked.from_file(u.as_url()) {
					map.insert(u.into(), m.intern());
				}
				map.insert(u.into(), m.intern());
				map
			});

		drop(linked);
		if updates.is_empty() {
			succ!();
		}

		let updated = |u| updates.contains_key(&UrlCov::new(u));
		let affected: Files = cx
			.current()
			.paginate(cx.current().page)
			.iter()
			.filter(|&f| updated(f.as_url()))
			.cloned()
			.collect();

		let repeek = cx.hovered_url().is_some_and(updated);
		let respot = cx.tab().spot.url().is_some_and(updated);
		cx.mgr.mimetype.extend(updates);

		if repeek {
			act!(mgr:peek, cx)?;
		}
		if respot {
			act!(mgr:spot_do, cx)?;
		}

		cx.tasks.fetch_paged(cx.tab(), &affected, &cx.mgr.mimetype);
		cx.tasks.preload_paged(cx.tab(), &affected, &cx.mgr.mimetype);

		succ!(render!());
	}
}

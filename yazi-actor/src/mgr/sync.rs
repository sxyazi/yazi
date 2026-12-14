use anyhow::Result;
use yazi_core::{Ctx, tab::Preference};
use yazi_macro::{render, render_and, succ};
use yazi_parser::{VoidForm, mgr::SortFormFor};
use yazi_shared::data::Data;

use crate::{Actor, act};

pub struct Sync;

impl Actor for Sync {
	type Form = VoidForm;

	const NAME: &str = "sync";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		// Sync the preview first, as `mgr:hover` may change it.
		Self::apply(cx, SortFormFor::Preview);

		if Self::apply(cx, SortFormFor::Current) | Self::apply(cx, SortFormFor::Parent) {
			act!(mgr:hover, cx)?;
		}

		succ!()
	}
}

impl Sync {
	fn apply(cx: &mut Ctx, target: SortFormFor) -> bool {
		let Preference { sorter, show_hidden, .. } = cx.tab().pref;
		let Some(mut f) = target.folder_mut(cx) else { return false };

		if f.stage.is_loading() {
			render!();
			return false;
		}

		f.entries.set_hidden(show_hidden);
		f.entries.set_sorter(sorter);
		if f.entries.needs_sort() {
			act!(mgr:sort_dir, cx, f.url.clone()).ok();
			f = target.folder_mut(cx).unwrap();
		}

		let changed = render_and!(f.entries.catchup_revision());
		if changed && target == SortFormFor::Preview {
			f.repos(None);
		}

		changed
	}
}

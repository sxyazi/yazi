use anyhow::Result;
use yazi_core::{Ctx, tab::{Folder, Preference}};
use yazi_macro::{render, render_and, succ};
use yazi_parser::VoidForm;
use yazi_shared::data::Data;

use crate::{Actor, act};

pub struct Sync;

impl Actor for Sync {
	type Form = VoidForm;

	const NAME: &str = "sync";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		let Preference { sorter, show_hidden, .. } = cx.tab().pref;
		let apply = |f: &mut Folder| {
			if f.stage.is_loading() {
				render!();
				return false;
			}

			f.entries.set_hidden(show_hidden);
			f.entries.set_sorter(sorter);
			render_and!(f.entries.catchup_revision())
		};

		// Sync the preview first, as `mgr:hover` may change it.
		if let Some(h) = cx.hovered_folder_mut()
			&& apply(h)
		{
			h.repos(None);
		}

		if apply(cx.current_mut()) | cx.parent_mut().is_some_and(apply) {
			act!(mgr:hover, cx)?;
		}

		succ!();
	}
}

use anyhow::Result;
use yazi_core::{Ctx, tab::{Folder, Preference}};
use yazi_macro::{render, render_and, succ};
use yazi_shim::OptionExt;
use yazi_parser::VoidForm;
use yazi_shared::{data::Data, path::DynPath};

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

			// The sort can move the hovered entry; follow its key through the
			// reorder instead of leaving the cursor on the old row. This also
			// covers the parent pane while search results are shown.
			let hovered = f.hovered_key().owned();
			f.entries.set_show_hidden(show_hidden);
			f.entries.set_sorter(sorter);
			let changed = f.entries.catchup_revision();
			if changed {
				render!(f.repos(hovered.as_ref().map(|k| k.dyn_path())));
			}
			render_and!(changed)
		};

		// Apply to CWD and parent
		if apply(cx.current_mut()) | cx.parent_mut().is_some_and(apply) {
			act!(mgr:hover, cx)?;
		}

		// Apply to hovered
		if let Some(h) = cx.hovered_folder_mut()
			&& apply(h)
		{
			h.repos(None);
		}

		succ!();
	}
}

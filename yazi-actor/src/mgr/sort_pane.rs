use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::{mgr::{SortForm, SortFormFor}, spark::SparkKind};
use yazi_shared::{Source, data::Data};

use crate::Actor;

pub struct SortPane;

impl Actor for SortPane {
	type Form = SortForm;

	const NAME: &str = "sort_pane";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		if let Some(sorter) = form.propose(cx.tab().pref.sorter)
			&& let Some(folder) = form.r#for.folder_mut(cx)
		{
			folder.entries.set_sorter(sorter);
		}

		succ!()
	}

	fn hook(cx: &Ctx, form: &Self::Form) -> Option<SparkKind> { Self::pending(cx, form.r#for) }
}

impl SortPane {
	pub(super) fn pending(cx: &Ctx, pane: SortFormFor) -> Option<SparkKind> {
		let f = pane.folder(cx)?;

		match cx.source() {
			Source::Key => Some(SparkKind::KeySortPane),
			Source::Ind
				if !f.stage.is_loading()
					&& f.entries.version != f.entries.revision
					&& !f.entries.is_empty() =>
			{
				Some(SparkKind::IndSortPane)
			}
			_ => None,
		}
	}
}

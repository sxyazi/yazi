use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::{mgr::{SortForm, SortFormFor}, spark::SparkKind};
use yazi_shared::{Source, data::Data};

use crate::{Actor, act, mgr::Checkpoint};

pub struct Sort;

impl Actor for Sort {
	type Form = SortForm;

	const NAME: &str = "sort";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		if cx.level == 1 {
			let cx = &mut Checkpoint::new(cx);
			Self::apply(cx, form);
			return act!(mgr:sync, cx);
		}

		Self::apply(cx, form);
		succ!()
	}

	fn hook(cx: &Ctx, _: &Self::Form) -> Option<SparkKind> {
		match cx.source() {
			Source::Ind => Some(SparkKind::IndSort),
			Source::Key => Some(SparkKind::KeySort),
			_ => None,
		}
	}
}

impl Sort {
	fn apply(cx: &mut Ctx, form: SortForm) {
		let Some(sorter) = form.propose(cx.tab().pref.sorter) else { return };

		if form.r#for == SortFormFor::Tab {
			cx.tab_mut().pref.sorter = sorter;
		} else if let Some(folder) = form.r#for.folder_mut(cx) {
			folder.entries.set_sorter(sorter);
		}
	}
}

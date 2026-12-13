use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::{mgr::{SortForm, SortFormFor}, spark::SparkKind};
use yazi_shared::{Source, data::Data};

use crate::{Actor, act, delegate, mgr::{Checkpoint, SortPane}};

pub struct Sort;

impl Actor for Sort {
	type Form = SortForm;

	const NAME: &str = "sort";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		if cx.level == 1 {
			let cx = &mut Checkpoint::new(cx);
			Self::apply(cx, form)?;
			return act!(mgr:sync, cx);
		}

		Self::apply(cx, form)
	}

	fn hook(cx: &Ctx, _: &Self::Form) -> Option<SparkKind> {
		match cx.source() {
			Source::Ind if Self::pending(cx).next().is_some() => Some(SparkKind::IndSort),
			Source::Key => Some(SparkKind::KeySort),
			_ => None,
		}
	}
}

impl Sort {
	fn apply(cx: &mut Ctx, form: SortForm) -> Result<Data> {
		if form.r#for != SortFormFor::Tab {
			return delegate!(mgr:sort_pane, cx, form);
		}

		let pref = &mut cx.tab_mut().pref;
		if let Some(new) = form.propose(pref.sorter) {
			pref.sorter = new;
		}

		for pane in Self::pending(cx) {
			delegate!(mgr:sort_pane, cx, pane).ok();
		}

		succ!()
	}

	fn pending(cx: &Ctx) -> impl Iterator<Item = SortFormFor> + use<> {
		use SortFormFor::*;

		[Current, Parent, Preview].map(|p| SortPane::pending(cx, p).map(|_| p)).into_iter().flatten()
	}
}

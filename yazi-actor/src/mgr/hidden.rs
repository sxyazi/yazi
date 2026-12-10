use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::{mgr::HiddenForm, spark::SparkKind};
use yazi_shared::{Source, data::Data};

use crate::{Actor, act, mgr::Checkpoint};

pub struct Hidden;

impl Actor for Hidden {
	type Form = HiddenForm;

	const NAME: &str = "hidden";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		let pref = &mut cx.tab_mut().pref;
		pref.show_hidden = form.state.bool(pref.show_hidden);

		if cx.level == 1 {
			act!(mgr:sync, Checkpoint::new(cx))?;
		}

		succ!()
	}

	fn hook(cx: &Ctx, _: &Self::Form) -> Option<SparkKind> {
		match cx.source() {
			Source::Ind => Some(SparkKind::IndHidden),
			Source::Key => Some(SparkKind::KeyHidden),
			_ => None,
		}
	}
}

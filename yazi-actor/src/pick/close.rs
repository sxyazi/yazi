use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::{render, succ};
use yazi_parser::pick::CloseForm;
use yazi_shared::data::Data;

use crate::Actor;

pub struct Close;

impl Actor for Close {
	type Form = CloseForm;

	const NAME: &str = "close";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		let pick = &mut cx.pick;
		if form.index.is_some_and(|i| i >= pick.items.len()) {
			succ!();
		}

		if let Some(cb) = pick.callback.take() {
			_ = cb.send(form.submit.then_some(form.index.unwrap_or(pick.cursor)));
		}

		pick.cursor = 0;
		pick.offset = 0;
		pick.visible = false;
		succ!(render!());
	}
}

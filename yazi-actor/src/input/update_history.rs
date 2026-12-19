use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::input::UpdateHistoryForm;
use yazi_shared::data::Data;

use crate::Actor;

pub struct UpdateHistory;

impl Actor for UpdateHistory {
	type Form = UpdateHistoryForm;

	const NAME: &str = "update_history";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		cx.input.histories = form.0.into();
		succ!();
	}
}

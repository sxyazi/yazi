use anyhow::Result;
use yazi_core::{Ctx, mgr::Yanked};
use yazi_macro::render;
use yazi_parser::mgr::YankForm;
use yazi_shared::data::Data;

use crate::{Actor, act};

pub struct Yank;

impl Actor for Yank {
	type Form = YankForm;

	const NAME: &str = "yank";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		act!(mgr:escape_visual, cx)?;

		cx.mgr.yanked = Yanked::from_files(form.cut, cx.tab().target_files(false));
		render!(cx.mgr.yanked.catchup_revision(true));

		act!(mgr:escape_select, cx)
	}
}

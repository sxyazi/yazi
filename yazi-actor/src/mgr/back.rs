use anyhow::Result;
use yazi_core::{Ctx, mgr::CdSource};
use yazi_macro::succ;
use yazi_parser::VoidForm;
use yazi_shared::data::Data;
use yazi_shim::OptionExt;

use crate::{Actor, act};

pub struct Back;

impl Actor for Back {
	type Form = VoidForm;

	const NAME: &str = "back";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		if let Some(u) = cx.tab_mut().backstack.shift_backward().owned() {
			act!(mgr:cd, cx, (u, CdSource::Back))?;
		}
		succ!();
	}
}

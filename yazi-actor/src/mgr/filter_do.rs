use anyhow::Result;
use yazi_core::Ctx;
use yazi_fs::Filter;
use yazi_macro::{render, succ};
use yazi_parser::mgr::FilterForm;
use yazi_shared::data::Data;
use yazi_shim::StrExt;

use crate::{Actor, act};

pub struct FilterDo;

impl Actor for FilterDo {
	type Form = FilterForm;

	const NAME: &str = "filter_do";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		let filter = opt.query.non_empty().map(|s| Filter::new(s, opt.case)).transpose()?;

		let hovered = cx.hovered().map(|f| f.key().into());
		cx.current_mut().entries.set_filter(filter);

		if cx.hovered().map(|f| f.key()) != hovered.as_ref().map(Into::into) {
			act!(mgr:hover, cx, hovered)?;
			act!(mgr:peek, cx)?;
			act!(mgr:watch, cx).ok();
		}

		if opt.done {
			act!(mgr:update_paged, cx)?;
		}

		succ!(render!());
	}
}

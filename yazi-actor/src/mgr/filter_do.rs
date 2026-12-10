use anyhow::Result;
use yazi_core::Ctx;
use yazi_fs::Filter;
use yazi_macro::{render, succ};
use yazi_parser::mgr::FilterForm;
use yazi_shared::data::Data;
use yazi_shim::{OptionExt, StrExt};

use crate::{Actor, act, mgr::Checkpoint};

pub struct FilterDo;

impl Actor for FilterDo {
	type Form = FilterForm;

	const NAME: &str = "filter_do";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		let filter = opt.query.non_empty().map(|s| Filter::new(s, opt.case)).transpose()?;

		let cx = &mut Checkpoint::new(cx);
		cx.current_mut().entries.set_filter(filter);

		let hovered = cx.saved_hovered_key();
		if cx.hovered_key() != hovered {
			act!(mgr:hover, cx, hovered.owned())?;
			act!(mgr:sync, cx)?;
		}

		if opt.done {
			act!(mgr:update_paged, cx)?;
		}

		succ!(render!());
	}
}

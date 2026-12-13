use anyhow::Result;
use yazi_core::Ctx;
use yazi_fs::Filter;
use yazi_macro::{render, succ};
use yazi_parser::mgr::FilterForm;
use yazi_shared::{data::Data, path::PathOptionExt};
use yazi_shim::{OptionExt, StrExt};

use crate::{Actor, act, mgr::Checkpoint};

pub struct FilterDo;

impl Actor for FilterDo {
	type Form = FilterForm;

	const NAME: &str = "filter_do";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		let filter = opt.query.non_empty().map(|s| Filter::new(s, opt.case)).transpose()?;

		let cx = &mut Checkpoint::new(cx);
		let hovered = cx.hovered_key().owned();
		let current = cx.current_mut();

		let revealed = current.entries.set_filter(filter);
		if revealed && !current.stage.is_loading() {
			current.entries.catchup_revision();
		}

		if hovered.as_dyn_path() != cx.hovered_key() {
			act!(mgr:hover, cx, hovered)?;
		}

		if opt.done && !revealed {
			act!(mgr:update_paged, cx)?;
		}

		succ!(render!());
	}
}

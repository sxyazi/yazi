use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::mgr::{SpotDoForm, SpotOpt};
use yazi_shared::{data::Data, pool::InternStr};
use yazi_shim::vec::VecExt;

use crate::{Actor, act};

pub struct SpotDo;

impl Actor for SpotDo {
	type Form = SpotDoForm;

	const NAME: &str = "spot_do";

	fn act(cx: &mut Ctx, Self::Form { files, skip, force }: Self::Form) -> Result<Data> {
		if cx.scope.is_cancelled() {
			succ!();
		}

		if files.is_empty() {
			let Some(targets) = cx.spot().targets.clone().non_empty() else { succ!() };
			return act!(mgr:spot, cx, SpotOpt { targets, skip, force });
		}

		let mime = match files.as_slice() {
			[file] if let Some(m) = cx.mgr.mimetype.owned(&file.url) => m,
			[_] => {
				cx.tasks.fetch_paged(cx.tab(), &files, &cx.mgr.mimetype);
				"unknown/loading".intern()
			}
			_ => "multi/unknown".intern(),
		};

		if let Some(mut spot) = cx.spot_mut().with_spotter(&files[0], &mime) {
			spot.skip = skip.unwrap_or(spot.skip);
			spot.go(files, mime, force);
		}

		succ!();
	}
}

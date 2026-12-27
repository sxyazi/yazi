use anyhow::Result;
use yazi_core::{Ctx, spot::SpotLock};
use yazi_macro::{render, succ};
use yazi_parser::ArrowForm;
use yazi_shared::data::Data;

use crate::{Actor, act};

pub struct Arrow;

impl Actor for Arrow {
	type Form = ArrowForm;

	const NAME: &str = "arrow";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		let spot = &mut cx.tab_mut().spot;
		let Some(lock) = SpotLock::active_mut(&mut spot.lock) else { succ!() };

		let len = lock.len().unwrap_or(u16::MAX as _);
		let old = lock.selected();
		let new = form.step.add(old.unwrap_or(spot.skip), len, 0, 0, 0);
		let (Some(table), Some(old)) = (lock.table_mut(), old) else {
			return act!(mgr:spot_do, cx, new);
		};

		spot.skip = new;
		spot.sig.skip = new; // Prevent a row change alone from restarting the spotter on re-spot.
		table.select(Some(new));
		succ!(render!(new != old));
	}
}

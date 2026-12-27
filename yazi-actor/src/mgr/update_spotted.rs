use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::{render, succ};
use yazi_parser::mgr::UpdateSpottedForm;
use yazi_shared::{data::Data, scope::ScopeLike};

use crate::Actor;

pub struct UpdateSpotted;

impl Actor for UpdateSpotted {
	type Form = UpdateSpottedForm;

	const NAME: &str = "update_spotted";

	fn act(cx: &mut Ctx, Self::Form { mut lock }: Self::Form) -> Result<Data> {
		if cx.scope.is_cancelled() {
			succ!();
		}

		let spot = &mut cx.tab_mut().spot;
		if let Some(prev) = &spot.lock
			&& !prev.scope().is_cancelled()
			&& let Some(table) = lock.table_mut()
			&& table.selected().is_none()
		{
			table.select(prev.selected());
		}

		spot.skip = lock.selected().unwrap_or(spot.skip);
		spot.sig.skip = spot.skip; // Prevent a row change alone from restarting the spotter on re-spot.
		spot.lock = Some(lock);
		succ!(render!());
	}
}

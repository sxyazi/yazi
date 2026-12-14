use anyhow::Result;
use yazi_core::Ctx;
use yazi_dds::Pubsub;
use yazi_macro::{log_if_err, render, succ, tab};
use yazi_parser::mgr::HoverForm;
use yazi_shared::{data::Data, path::PathOptionExt, url::UrlLike};

use crate::{Actor, act};

pub struct Hover;

impl Actor for Hover {
	type Form = HoverForm;

	const NAME: &str = "hover";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		let tab = tab!(cx);

		// Parent should always track CWD
		if let Some(p) = &mut tab.parent {
			render!(p.repos(Some(tab.current.key())));
		}

		// Repos CWD
		render!(tab.current.repos(form.key.as_dyn_path()));

		// Turn on tracing
		if form.key.as_dyn_path().is_some_and(|k| tab.hovered_key() == Some(k)) {
			// `hover(Some)` occurs after user actions, such as create, rename, reveal, etc.
			// At this point, it's intuitive to track the entry regardless.
			tab.current.trace = form.key;
			cx.tasks.scheduler.behavior.reset();
		}

		// Publish through DDS
		let tab = tab!(cx);
		log_if_err!(Pubsub::pub_after_hover(tab.id, tab.hovered_url()));
		succ!();
	}
}

impl Hover {
	pub(super) fn refresh(cx: &mut Ctx) -> Result<()> {
		act!(mgr:hover, cx)?;
		act!(mgr:sync, cx)?;
		act!(mgr:peek, cx)?;
		act!(mgr:watch, cx).ok();
		Ok(())
	}
}

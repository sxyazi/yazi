use anyhow::Result;
use yazi_core::{Ctx, mgr::CdSource};
use yazi_fs::{engine::Reroute, op::FilesOp};
use yazi_macro::succ;
use yazi_parser::mgr::DisplaceDoForm;
use yazi_shared::{data::Data, path::PathLike, url::UrlLike};

use crate::{Actor, act, mgr::Hover};

pub struct DisplaceDo;

impl Actor for DisplaceDo {
	type Form = DisplaceDoForm;

	const NAME: &str = "displace_do";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		if cx.cwd() != opt.from {
			succ!()
		}

		let Reroute { url, reveal } = match opt.to {
			Ok(route) => route,
			Err(e) => return act!(mgr:update_files, cx, FilesOp::Fail(opt.from, e)),
		};

		// Replace the alias in history to avoid rerouting it again
		if !reveal {
			cx.tab_mut().backstack.replace(&url);
		} else if let Some((trail, _)) = url.pair() {
			cx.tab_mut().backstack.replace(trail);
		}

		// Reveal the target in its parent
		if reveal {
			return act!(mgr:reveal, cx, (url, CdSource::Displace));
		}

		// Enter the resolved directory then restore its hover by key
		let trace = cx.current().trace.as_ref().map(|p| p.to_kind(url.key().kind()));
		act!(mgr:cd, cx, (url, CdSource::Displace))?;

		if let Some(Ok(trace)) = trace {
			cx.current_mut().trace = Some(trace);
			Hover::refresh(cx)?;
		}
		succ!();
	}
}

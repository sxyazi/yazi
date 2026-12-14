use anyhow::Result;
use yazi_core::Ctx;
use yazi_fs::CWD;
use yazi_macro::{succ, tab};
use yazi_parser::VoidForm;
use yazi_shared::{data::Data, url::UrlLike};
use yazi_watcher::MgrProxy;

use crate::Actor;

pub struct Refresh;

impl Actor for Refresh {
	type Form = VoidForm;

	const NAME: &str = "refresh";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		CWD.set(cx.active().cwd(), Self::cwd_changed);

		let tab = tab!(cx);
		cx.core.mgr.watcher.refresher.request(
			[Some(&mut tab.current), tab.parent.as_mut()]
				.into_iter()
				.flatten()
				.filter(|f| f.is_absolute() || !f.auth().is_local())
				.filter_map(|f| f.take_refresh(true)),
		);

		succ!()
	}
}

impl Refresh {
	fn cwd_changed() {
		if !CWD.load().auth().is_local() {
			MgrProxy::watch();
		}
	}
}

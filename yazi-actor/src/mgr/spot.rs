use anyhow::Result;
use futures::{StreamExt, stream};
use tokio::select;
use yazi_core::Ctx;
use yazi_fs::files::Files;
use yazi_macro::succ;
use yazi_parser::mgr::{SpotDoForm, SpotOpt};
use yazi_proxy::MgrProxy;
use yazi_shared::{data::Data, scope::{Scope, ScopeLike}};
use yazi_shim::vec::VecExt;
use yazi_vfs::engine;

use crate::{Actor, act};

pub struct Spot;

impl Actor for Spot {
	type Form = SpotOpt;

	const NAME: &str = "spot";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		if !form.targets.is_empty() {
			tokio::spawn(Self::resolve(form, cx.spot().to_scope()));
			succ!();
		}

		act!(mgr:escape_visual, cx)?;
		let files: Files = cx.tab().target_files(false).cloned().collect();

		let Some(files) = files.non_empty() else { succ!() };
		act!(mgr:spot_do, cx, SpotDoForm { files, skip: form.skip, force: form.force })
	}
}

impl Spot {
	async fn resolve(form: SpotOpt, scope: Scope) {
		let it = stream::iter(form.targets)
			.map(engine::file)
			.buffered(3)
			.filter_map(|f| async move { f.ok() });

		let files: Files = select! {
			biased;
			_ = scope.cancelled() => return,
			r = it.collect() => r,
		};

		if !files.is_empty() {
			MgrProxy::spot_do(scope, files, form.skip, form.force);
		}
	}
}

use mlua::ObjectLike;
use yazi_binding::position::{Offset, Origin, Position};
use yazi_config::LAYOUT;
use yazi_fs::FsHash64;
use yazi_macro::{emit, relay};
use yazi_runner::previewer::PeekJob;
use yazi_scheduler::TaskSummary;
use yazi_shared::{scope::Scope, url::AsUrl};
use yazi_shim::fs::Error;
use yazi_widgets::Renderable;

use crate::{app::PluginOpt, spot::SpotLock, tab::PreviewLock};

pub struct AppProxy;

impl AppProxy {
	pub fn plugin_do(opt: PluginOpt) {
		emit!(Call(relay!(app:plugin_do).with_any("opt", opt)));
	}

	pub(crate) fn plugin_peek(job: PeekJob) {
		Self::plugin_do(PluginOpt::new_callback(job, |_, plugin, job| {
			plugin
				.call_method("peek", job.clone())
				.inspect_err(|e| MgrProxy::update_peeked_error(job, e.to_string()))
		}));
	}

	pub(crate) fn update_progress(summary: TaskSummary) {
		emit!(Call(relay!(app:update_progress).with_any("summary", summary)));
	}
}

// --- Mgr
pub struct MgrProxy;

impl MgrProxy {
	pub(crate) fn update_paged_by<U>(page: usize, only_if: U)
	where
		U: AsUrl,
	{
		emit!(Call(relay!(mgr:update_paged, [page]).with("only-if", only_if.as_url())));
	}

	pub fn update_peeked(scope: Scope, lock: PreviewLock) {
		emit!(Call(relay!(mgr:update_peeked).with_scope(scope).with_any("lock", lock)));
	}

	pub(crate) fn update_peeked_error(job: PeekJob, error: String) {
		let area = LAYOUT.get().preview;
		Self::update_peeked(job.scope, PreviewLock {
			url:  job.file.url.hash_id(),
			area: area.into(),
			data: vec![
				Renderable::Clear(Default::default()).with_area(area),
				Renderable::from(Error::other(error)).with_area(area),
			],
		});
	}

	pub fn update_spotted(lock: SpotLock) {
		emit!(Call(relay!(mgr:update_spotted).with_scope(&lock).with_any("lock", lock)));
	}

	pub(crate) fn update_spotted_error(scope: Scope, error: String) {
		let area =
			Position::new(Origin::Center, Offset { width: 60, height: 20, ..Default::default() });

		Self::update_spotted(SpotLock {
			scope,
			data: vec![
				Renderable::Clear(Default::default()).with_area(area),
				Renderable::from(Error::other(error)).with_area(area),
			],
		});
	}
}

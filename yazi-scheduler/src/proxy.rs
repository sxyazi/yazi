use tokio::sync::mpsc;
use yazi_binding::Permit;
use yazi_macro::{emit, relay};
use yazi_shared::{event::Replier, id::Id, url::UrlBuf};
use yazi_shim::SStr;
use yazi_term::YIELD_TO_SUBPROCESS;

pub struct AppProxy;

impl AppProxy {
	#[must_use]
	pub async fn suspend() -> Permit {
		let permit = Permit::new(YIELD_TO_SUBPROCESS.acquire().await.unwrap(), Self::resume());
		Self::stop().await;
		permit
	}

	pub async fn resume() {
		let (tx, mut rx) = mpsc::unbounded_channel();
		emit!(Call(relay!(app:resume).with_replier(tx)));
		rx.recv().await;
	}

	pub async fn stop() {
		let (tx, mut rx) = mpsc::unbounded_channel();
		Self::stop_with(Some(tx.into()));
		rx.recv().await;
	}

	pub fn stop_with(replier: Option<Replier>) {
		let mut action = relay!(app:stop);
		if let Some(replier) = replier {
			action = action.with_replier(replier);
		}
		emit!(Call(action));
	}
}

// --- Tasks
pub(crate) struct TasksProxy;

impl TasksProxy {
	pub(crate) fn update_succeed<I>(id: Id, urls: I, track: bool)
	where
		I: IntoIterator,
		I::Item: Into<UrlBuf>,
	{
		emit!(Call(
			relay!(tasks:update_succeed, [id])
				.with_list("urls", urls.into_iter().map(Into::into))
				.with("track", track)
		));
	}
}

// --- Notify
pub struct NotifyProxy;

impl NotifyProxy {
	pub fn push_warn(title: impl Into<SStr>, content: impl Into<SStr>) {
		emit!(Call(
			relay!(notify:push, [content.into(), title.into()])
				.with("level", SStr::Borrowed("warn"))
				.with("timeout", 5f64)
		));
	}

	pub fn push_error(title: impl Into<SStr>, content: impl Into<SStr>) {
		emit!(Call(
			relay!(notify:push, [content.into(), title.into()])
				.with("level", SStr::Borrowed("error"))
				.with("timeout", 10f64)
		));
	}
}

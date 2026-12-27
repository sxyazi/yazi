use std::ops::{Deref, DerefMut};

use yazi_config::YAZI;
use yazi_fs::{file::File, files::Files};
use yazi_macro::render;
use yazi_runner::{Runner, spot::{SpotError, SpotJob}};
use yazi_shared::{pool::Symbol, scope::{Scope, ScopeLike}};
use yazi_shim::IteratorExt;

use super::{Spot, SpotSig};
use crate::{MgrProxy, tab::Tab};

pub struct SpotMut<'a> {
	inner:  &'a mut Spot,
	parent: &'a Scope,
}

impl Deref for SpotMut<'_> {
	type Target = Spot;

	fn deref(&self) -> &Self::Target { self.inner }
}

impl DerefMut for SpotMut<'_> {
	fn deref_mut(&mut self) -> &mut Self::Target { self.inner }
}

impl<'a> From<&'a mut Tab> for SpotMut<'a> {
	fn from(tab: &'a mut Tab) -> Self { Self { inner: &mut tab.spot, parent: &tab.scope } }
}

impl SpotMut<'_> {
	fn renew(&mut self) {
		self.scope.cancel();
		self.scope = self.parent.child();
	}

	pub fn reset(&mut self) {
		self.renew();
		self.reset_request();
		render!(self.lock.take().is_some());
	}

	fn reset_request(&mut self) {
		self.targets.clear();
		self.spotter = None;
		self.skip = 0;
		self.sig = Default::default();
	}

	pub fn with_spotter(mut self, file: &File, mime: &str) -> Option<Self> {
		let Some(spotter) = YAZI.plugin.spotters.matches(file, mime) else {
			self.reset();
			return None;
		};

		if self.spotter.as_ref().is_some_and(|prev| !prev.same_arc(&spotter)) {
			self.reset_request();
		}

		self.spotter = Some(spotter);
		Some(self)
	}

	pub fn go(mut self, files: Files, mime: Symbol<str>, force: bool) {
		let eq = self.targets.iter().eq(files.urls());
		let sig = SpotSig::new(&files, &mime, self.skip);
		if !force && eq && self.same_job(sig) {
			return;
		}

		self.renew();
		if !eq {
			self.targets.clear();
			self.targets.extend(files.urls().owned());
		}

		self.sig = sig;
		let spotter = self.spotter.clone().unwrap();
		let job = SpotJob { spotter, files, mime, skip: self.skip, scope: self.to_scope() };

		tokio::spawn(async move {
			let scope = job.to_scope();
			match Runner::spot(job).await {
				Ok(()) | Err(SpotError::Cancelled) => {}
				Err(e) => MgrProxy::update_spotted_error(scope, e.to_string()),
			}
		});
	}
}

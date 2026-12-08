use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Timeout {
	timeout: Option<Duration>,
	start:   Instant,
}

impl Timeout {
	pub(crate) fn new(timeout: Option<Duration>) -> Self { Self { timeout, start: Instant::now() } }

	pub(crate) fn elapsed(&self) -> bool {
		self.timeout.is_some_and(|timeout| self.start.elapsed() >= timeout)
	}

	pub(crate) fn leftover(&self) -> Option<Duration> {
		self.timeout.map(|timeout| timeout.saturating_sub(self.start.elapsed()))
	}
}

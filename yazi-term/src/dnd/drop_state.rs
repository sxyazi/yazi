use std::{io, mem};

use tokio::sync::mpsc;

use super::{DROP_STATE, DropBatch, DropBuffer};
use crate::parser::StateOsc72;

pub(crate) struct DropState {
	key:      (u32, u32),
	sender:   Option<DropBuffer>,
	progress: bool,
}

impl DropState {
	pub(super) fn register(key: (u32, u32)) -> io::Result<mpsc::Receiver<io::Result<DropBatch>>> {
		let mut me = DROP_STATE.lock();
		if me.is_some() {
			return Err(io::Error::other("A file drop is already in progress"));
		}

		let (tx, rx) = mpsc::channel(1);
		*me = Some(Self { key, sender: Some(DropBuffer::new(tx)), progress: false });
		Ok(rx)
	}

	pub(super) fn unregister(mut rx: mpsc::Receiver<io::Result<DropBatch>>) {
		let mut me = DROP_STATE.lock();
		// Invalidate in-flight frames before another receiver can register.
		rx.close();
		*me = None;
	}

	pub(crate) fn consume(state: &StateOsc72, payload: &[u8]) {
		let Some(mut buf) = Self::take_frame((state.x as _, state.y as _)) else {
			return;
		};

		let keep = buf.fill_frame(state, payload);
		Self::commit_frame(buf, keep);
	}

	fn take_frame(key: (u32, u32)) -> Option<DropBuffer> {
		let mut me = DROP_STATE.lock();
		let me = me.as_mut().filter(|state| state.key == key)?;

		let buf = me.sender.as_mut()?.take();
		me.progress = true;

		Some(buf)
	}

	fn commit_frame(buf: DropBuffer, keep: bool) {
		let mut me = DROP_STATE.lock();

		// unregister() closes the channel, then sets the state to None.
		// Only write back if the channel is still open and the state is Some.
		if let Some(me) = me.as_mut().filter(|_| !buf.is_closed()) {
			me.sender = keep.then_some(buf);
		}
	}

	pub(super) fn take_progress(&mut self) -> bool { mem::take(&mut self.progress) }
}

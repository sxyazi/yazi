use std::{io::{self, ErrorKind}, mem::DropGuard, time::Duration};

use tokio::{sync::mpsc::{self, error::TryRecvError}, time::timeout};
use yazi_macro::writef;
use yazi_tty::{TTY, sequence::ReadDrop};

use super::{DROP_STATE, DropBatch, DropState};

pub struct DropReceiver;

impl DropReceiver {
	pub async fn recv<F>(mime: u32, idx: u32, mut f: F) -> io::Result<()>
	where
		F: AsyncFnMut(DropBatch) -> io::Result<()>,
	{
		let mut rx = DropGuard::new(DropState::register((mime, idx))?, DropState::unregister);
		writef!(TTY.lockout(), "{}", ReadDrop::File { idx, mime })?;

		while let Some(batch) = Self::recv_batch(&mut rx).await? {
			f(batch).await?;
		}
		Ok(())
	}

	async fn recv_batch(
		rx: &mut mpsc::Receiver<io::Result<DropBatch>>,
	) -> io::Result<Option<DropBatch>> {
		loop {
			if let Ok(msg) = timeout(Duration::from_secs(30), rx.recv()).await {
				return msg.transpose();
			}

			let mut me = DROP_STATE.lock();
			match rx.try_recv() {
				Ok(msg) => return msg.map(Some),
				Err(TryRecvError::Disconnected) => return Ok(None),
				Err(TryRecvError::Empty) if me.as_mut().is_some_and(DropState::take_progress) => continue,
				Err(TryRecvError::Empty) => {
					return Err(io::Error::new(ErrorKind::TimedOut, "File drop timed out"));
				}
			}
		}
	}
}

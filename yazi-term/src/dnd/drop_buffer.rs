use std::{io::{self, ErrorKind, Read}, mem};

use base64::{engine::general_purpose::STANDARD_NO_PAD_INDIFFERENT, read::DecoderReader};
use tokio::sync::mpsc;

use super::{DROP_BATCH, DropBatch};
use crate::parser::StateOsc72;

pub(super) struct DropBuffer {
	tx:       mpsc::Sender<io::Result<DropBatch>>,
	data:     Vec<u8>,
	link_dir: Option<bool>,
}

impl DropBuffer {
	pub(super) fn new(tx: mpsc::Sender<io::Result<DropBatch>>) -> Self {
		Self { tx, data: Vec::new(), link_dir: None }
	}

	pub(super) fn take(&mut self) -> Self {
		Self {
			tx:       self.tx.clone(),
			data:     mem::take(&mut self.data),
			link_dir: self.link_dir.take(),
		}
	}

	fn send(&self, result: io::Result<DropBatch>) -> io::Result<()> {
		self.tx.blocking_send(result).map_err(|_| ErrorKind::BrokenPipe.into())
	}

	fn flush(&mut self, is_link: bool) -> io::Result<()> {
		let data = mem::take(&mut self.data);
		self.send(Ok(match (is_link, self.link_dir) {
			(false, _) => DropBatch::File(data),
			(true, None) => DropBatch::Link(data),
			(true, Some(false)) => DropBatch::LinkFile(data),
			(true, Some(true)) => DropBatch::LinkDir(data),
		}))
	}

	pub(super) fn is_closed(&self) -> bool { self.tx.is_closed() }

	pub(super) fn fill_frame(&mut self, state: &StateOsc72, payload: &[u8]) -> bool {
		let is_link = state.upper_x == 1;
		if is_link {
			self.link_dir = state.link_dir.or(self.link_dir);
		}

		let result = if state.r#type == Some(b'R') {
			Err(io::Error::other(String::from_utf8_lossy(payload)))
		} else if state.upper_x > 1 || state.upper_y != 0 {
			// (X=0, Y=0) denotes a regular file, (X=1, Y=0) denotes a symlink.
			Err(io::Error::other("Only files and symbolic links can be dropped"))
		} else if payload.is_empty() && state.has_more {
			return true;
		} else if payload.is_empty() {
			_ = self.flush(is_link); // End of the transfer.
			return false;
		} else if is_link {
			self.fill_link_target(payload)
		} else {
			self.fill_file_batch(payload)
		};

		if let Err(e) = result {
			_ = self.send(Err(e));
			return false;
		}

		true
	}

	fn fill_link_target(&mut self, payload: &[u8]) -> io::Result<()> {
		let de = DecoderReader::new(payload, &STANDARD_NO_PAD_INDIFFERENT);

		de.take(4097usize.saturating_sub(self.data.len()) as u64).read_to_end(&mut self.data)?;
		if self.data.len() > 4096 {
			return Err(io::Error::new(ErrorKind::InvalidData, "Symbolic link target is too long"));
		}

		Ok(())
	}

	fn fill_file_batch(&mut self, payload: &[u8]) -> io::Result<()> {
		let mut de = DecoderReader::new(payload, &STANDARD_NO_PAD_INDIFFERENT);

		loop {
			let remaining = DROP_BATCH - self.data.len();
			self.data.reserve_exact(remaining);

			de.by_ref().take(remaining as u64).read_to_end(&mut self.data)?;
			if self.data.len() != DROP_BATCH {
				return Ok(());
			}

			self.flush(false)?;
		}
	}
}

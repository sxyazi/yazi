use std::io::{self, ErrorKind};

use ::tokio::sync::mpsc::Sender;

pub trait SenderExt {
	/// Returns Interrupted if the receiver is closed.
	fn ensure_open(&self) -> io::Result<()>;
}

impl<T> SenderExt for Sender<T> {
	fn ensure_open(&self) -> io::Result<()> {
		if self.is_closed() { Err(ErrorKind::Interrupted.into()) } else { Ok(()) }
	}
}

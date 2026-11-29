use std::io::{self, ErrorKind};

use mlua::{AnyUserData, IntoLuaMulti, MetaMethod, UserData, UserDataMethods};
use tokio::{sync::mpsc, task::JoinHandle};
use yazi_shim::fs::Error;

/// Producers send work increments and errors; their task must finish normally for the operation to succeed.
/// Dropping the receiver cancels the operation.
pub struct Transit {
	rx:      Option<mpsc::Receiver<io::Result<u64>>>,
	handle:  Option<JoinHandle<()>>,
	pending: Option<io::Result<u64>>,
}

impl Transit {
	pub fn new(rx: mpsc::Receiver<io::Result<u64>>, handle: JoinHandle<()>) -> Self {
		Self { rx: Some(rx), handle: Some(handle), pending: None }
	}

	pub fn completed() -> Self {
		Self { rx: None, handle: Some(tokio::spawn(async {})), pending: None }
	}

	pub fn unsupported() -> Self { Self { rx: None, handle: None, pending: None } }

	pub async fn is_supported(&mut self) -> bool {
		if self.rx.is_none() {
			return self.handle.is_some();
		}

		if self.pending.is_none() {
			self.pending = self.recv().await;
		}

		if matches!(&self.pending, Some(Err(e)) if e.kind() == io::ErrorKind::CrossesDevices) {
			*self = Self::unsupported();
			return false;
		}

		true
	}

	pub async fn recv(&mut self) -> Option<io::Result<u64>> {
		if let Some(value) = self.pending.take() {
			return Some(value);
		}

		if let Some(rx) = self.rx.as_mut()
			&& let Some(result) = rx.recv().await
		{
			if result.is_err() {
				self.rx = None;
			}
			return Some(result);
		}

		self.rx = None;
		self.handle.take()?.await.err().map(|e| Err(e.into()))
	}

	pub async fn forward(mut self, tx: &mpsc::Sender<io::Result<u64>>) -> io::Result<()> {
		while let Some(n) = self.recv().await {
			tx.send(Ok(n?)).await.map_err(|_| ErrorKind::Interrupted)?;
		}
		Ok(())
	}

	pub async fn total(self) -> io::Result<u64> { self.total_with(|_| {}).await }

	pub async fn total_with<F>(mut self, mut f: F) -> io::Result<u64>
	where
		F: FnMut(u64),
	{
		let mut total = 0;
		while let Some(n) = self.recv().await {
			let n = n?;
			total += n;
			f(n);
		}
		Ok(total)
	}
}

impl UserData for Transit {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		methods.add_async_meta_method_mut(MetaMethod::Call, |lua, mut me, ()| async move {
			match me.recv().await {
				Some(Ok(n)) => n.into_lua_multi(&lua),
				Some(Err(e)) => (false, Error::from(e)).into_lua_multi(&lua),
				None => ().into_lua_multi(&lua),
			}
		});
		methods.add_meta_function(MetaMethod::Close, |_, ud: AnyUserData| ud.destroy());
	}
}

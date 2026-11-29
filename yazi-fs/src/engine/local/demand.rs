use std::io;

use yazi_shared::url::AsUrl;

use crate::engine::{Attrs, FileBuilder, RwFile};

#[derive(Default)]
pub struct Demand(tokio::fs::OpenOptions);

impl FileBuilder for Demand {
	type File = RwFile;

	fn append(&mut self, append: bool) -> &mut Self {
		self.0.append(append);
		self
	}

	fn attrs<A>(&mut self, attrs: A) -> &mut Self
	where
		A: Into<Attrs>,
	{
		let _attrs = attrs.into();

		#[cfg(unix)]
		if let Some(mode) = _attrs.mode {
			self.0.mode(mode.bits() as _);
		}

		self
	}

	fn create(&mut self, create: bool) -> &mut Self {
		self.0.create(create);
		self
	}

	fn create_new(&mut self, create_new: bool) -> &mut Self {
		self.0.create_new(create_new);
		self
	}

	async fn open<U>(&self, url: U) -> io::Result<Self::File>
	where
		U: AsUrl,
	{
		let url = url.as_url();
		if let Some(path) = url.as_local() {
			Ok(RwFile::new(self.0.open(path).await?, path))
		} else {
			Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Not a local URL: {url}")))
		}
	}

	fn read(&mut self, read: bool) -> &mut Self {
		self.0.read(read);
		self
	}

	fn truncate(&mut self, truncate: bool) -> &mut Self {
		self.0.truncate(truncate);
		self
	}

	fn write(&mut self, write: bool) -> &mut Self {
		self.0.write(write);
		self
	}
}

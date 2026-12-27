use std::{io::{self, ErrorKind}, sync::Arc};

use mlua::FromLua;
use tokio::sync::mpsc;
use yazi_config::{VFS, vfs::ServiceLua};
use yazi_fs::{engine::{Attrs, Capabilities, Demand, Engine, Reroute, Transit}, file::File, identity::Sameness, remover, stat::Stat};
use yazi_runner::{Runner, provider::{ProvideJob, ProvideOp, ProvidePeer, ProvideResult}};
use yazi_shared::{domain::Domain, path::{DynPath, PathBufDyn}, strand::AsStrand, url::{AsUrl, Url, UrlBuf, UrlCow, UrlLike}};

use crate::engine::{RwFile, copier::{Copier, CopyStrategy}, lua::ReadDir};

pub struct Lua<'a> {
	pub(crate) url:     Url<'a>,
	pub(crate) service: Arc<ServiceLua>,
}

impl AsUrl for Lua<'_> {
	fn as_url(&self) -> Url<'_> { self.url }
}

impl UrlLike for Lua<'_> {}

impl<'a> Engine for Lua<'a> {
	type Demand = super::Demand;
	type File = super::File;
	type Me<'b> = Lua<'b>;
	type ReadDir = ReadDir;
	type UrlCow = UrlCow<'static>;

	async fn absolute(&self) -> io::Result<Self::UrlCow> {
		let url = self.to_url();

		Ok(self.call::<UrlBuf>(ProvideOp::Absolute { url }).await.0?.into())
	}

	async fn canonicalize(&self) -> io::Result<UrlBuf> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::Canonicalize { url }).await.0?)
	}

	async fn capabilities(&self) -> io::Result<Capabilities> {
		self
			.service
			.caps
			.get_or_try_init(|| async { Ok(self.call(ProvideOp::Capabilities).await.0?) })
			.await
			.copied()
	}

	async fn casefold(&self) -> io::Result<UrlBuf> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::Casefold { url }).await.0?)
	}

	async fn copy_from(&self, from: Url<'_>, attrs: Attrs, replace: bool) -> io::Result<Transit> {
		if !self.capabilities().await?.copy_from {
			return Ok(Transit::unsupported());
		}

		Ok(self.transfer(ProvideOp::CopyFrom {
			from: from.into(),
			to: self.to_url(),
			peer: ProvidePeer::new(from)?,
			attrs,
			replace,
		}))
	}

	async fn copy_to(&self, to: Url<'_>, attrs: Attrs, replace: bool) -> io::Result<Transit> {
		if !self.capabilities().await?.copy_to {
			return Ok(Transit::unsupported());
		}

		Ok(self.transfer(ProvideOp::CopyTo {
			from: self.to_url(),
			to: to.into(),
			peer: ProvidePeer::new(to)?,
			attrs,
			replace,
		}))
	}

	async fn create_dir(&self) -> io::Result<()> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::CreateDir { url }).await.ok()?)
	}

	async fn create_dir_all(&self) -> io::Result<()> {
		if self.capabilities().await?.create_dir_all {
			let url = self.to_url();
			Ok(self.call(ProvideOp::CreateDirAll { url }).await.ok()?)
		} else {
			self.create_dir_all_default().await
		}
	}

	async fn create_file(&self) -> io::Result<Self::File> {
		let url = self.to_url();
		let demand = Demand { create: true, truncate: true, write: true, ..Default::default() };

		let handle = self.call(ProvideOp::CreateFile { url }).await.0?;
		Ok(Self::File::new(handle, self.url, self.service.clone(), demand))
	}

	async fn create_file_new(&self) -> io::Result<Self::File> {
		let url = self.to_url();
		let demand = Demand { create_new: true, write: true, ..Default::default() };

		let handle = self.call(ProvideOp::CreateFileNew { url }).await.0?;
		Ok(super::File::new(handle, self.url, self.service.clone(), demand))
	}

	async fn domains(&self) -> io::Result<Vec<Domain<'static>>> {
		if !self.capabilities().await?.domains {
			return Err(ErrorKind::Unsupported.into());
		}

		Ok(self.call(ProvideOp::Domains).await.0?)
	}

	async fn file(&self) -> io::Result<File> {
		let op = ProvideOp::File { url: self.to_url(), handle: None };
		Self::check(self.url, self.call(op).await.0?)
	}

	async fn hardlink<P>(&self, to: P, follow: bool, _force: bool) -> io::Result<()>
	where
		P: DynPath,
	{
		let from = self.to_url();
		let to = to.dyn_path().to_owned();

		Ok(self.call(ProvideOp::Hardlink { from, to, follow }).await.ok()?)
	}

	async fn lstat(&self) -> io::Result<Stat> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::Lstat { url }).await.0?)
	}

	async fn move_from(&self, from: Url<'_>, attrs: Attrs, follow: bool) -> io::Result<Transit> {
		if !self.capabilities().await?.move_from {
			return Ok(Transit::unsupported());
		}

		Ok(self.transfer(ProvideOp::MoveFrom {
			from: from.into(),
			to: self.to_url(),
			peer: ProvidePeer::new(from)?,
			attrs,
			follow,
		}))
	}

	async fn move_to(&self, to: Url<'_>, attrs: Attrs, follow: bool) -> io::Result<Transit> {
		if !self.capabilities().await?.move_to {
			return Ok(Transit::unsupported());
		}

		Ok(self.transfer(ProvideOp::MoveTo {
			from: self.to_url(),
			to: to.into(),
			peer: ProvidePeer::new(to)?,
			attrs,
			follow,
		}))
	}

	async fn new<'b>(url: Url<'b>) -> io::Result<Self::Me<'b>> {
		Ok(Self::Me { url, service: VFS.service(url.auth())? })
	}

	async fn prepare(&self, from: Url<'_>, stat: Stat, force: bool) -> io::Result<UrlBuf> {
		if !self.capabilities().await?.prepare {
			return crate::engine::Prepare::prepare(self.url, stat, force).await;
		}

		Ok(self.call(ProvideOp::Prepare { to: self.to_url(), from: from.into(), stat, force }).await.0?)
	}

	async fn read_dir(self) -> io::Result<Self::ReadDir> {
		let url = self.to_url();
		let (tx, rx) = mpsc::channel(200);

		let job = ProvideJob::new(&self.service, ProvideOp::ReadDir { url });
		tokio::spawn(Runner::provide_stream(job, tx));

		Ok(ReadDir(rx))
	}

	async fn read_link(&self) -> io::Result<PathBufDyn> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::ReadLink { url }).await.0?)
	}

	async fn reroute(&self) -> io::Result<Reroute> {
		let cap = self.capabilities().await?.reroute;
		let mask = if self.is_absolute() { 0b10 } else { 0b01 };
		if cap & mask == 0 {
			return Err(ErrorKind::Unsupported.into());
		}

		let url = self.to_url();
		Ok(self.call(ProvideOp::Reroute { url }).await.0?)
	}

	async fn revalidate(&self, file: File) -> io::Result<Option<File>> {
		let new: Option<File> = self.call(ProvideOp::Revalidate { file }).await.0?;
		new.map(|f| Self::check(self.url, f)).transpose()
	}

	async fn remove_dir(&self) -> io::Result<()> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::RemoveDir { url }).await.ok()?)
	}

	async fn remove_dir_all(&self) -> io::Result<remover::Removal> {
		if !self.capabilities().await?.remove_dir_all {
			return Ok(crate::remover::Remover::spawn(self.to_url()));
		}

		let (tx, rx) = mpsc::channel(20);
		let handle = tokio::spawn(Runner::provide_stream(
			ProvideJob::new(&self.service, ProvideOp::RemoveDirAll { url: self.to_url() }),
			tx,
		));

		Ok(yazi_fs::remover::Removal::new(rx, handle))
	}

	async fn remove_file(&self) -> io::Result<()> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::RemoveFile { url }).await.ok()?)
	}

	async fn rename<U>(&self, to: U) -> io::Result<UrlBuf>
	where
		U: AsUrl,
	{
		let to = to.as_url();
		let op = ProvideOp::Rename { from: self.to_url(), to: to.to_owned() };

		let renamed: UrlBuf = self.call(op).await.0?;
		if renamed.loc() != to.loc() || !renamed.auth().same_namespace(to.auth()) {
			return Err(io::Error::new(ErrorKind::InvalidData, "rename returned an unrelated URL"));
		}

		Ok(renamed)
	}

	async fn same_entry(&self, other: Url<'_>) -> io::Result<Sameness> {
		if self.capabilities().await?.same_entry {
			let op = ProvideOp::SameEntry { url: self.to_url(), other: other.into() };
			Ok(self.call(op).await.0?)
		} else {
			crate::Identity::same_entry(self, other).await
		}
	}

	async fn same_file(&self, other: Url<'_>) -> io::Result<Sameness> {
		if self.capabilities().await?.same_file {
			let op = ProvideOp::SameFile { url: self.to_url(), other: other.into() };
			Ok(self.call(op).await.0?)
		} else {
			crate::Identity::same_file(self, other).await
		}
	}

	async fn set_attrs(&self, attrs: Attrs) -> io::Result<()> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::SetAttrs { url, attrs, handle: None }).await.ok()?)
	}

	async fn stat(&self) -> io::Result<Stat> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::Stat { url, handle: None }).await.0?)
	}

	async fn symlink_dir<S>(&self, original: S, force: bool) -> io::Result<()>
	where
		S: AsStrand,
	{
		let original = original.as_strand().encoded_bytes().to_vec();
		let url = self.to_url();

		Ok(self.call(ProvideOp::SymlinkDir { original, url, force }).await.ok()?)
	}

	async fn symlink_file<S>(&self, original: S, force: bool) -> io::Result<()>
	where
		S: AsStrand,
	{
		let original = original.as_strand().encoded_bytes().to_vec();
		let url = self.to_url();

		Ok(self.call(ProvideOp::SymlinkFile { original, url, force }).await.ok()?)
	}

	async fn trash(&self) -> io::Result<()> {
		let url = self.to_url();

		Ok(self.call(ProvideOp::Trash { url }).await.ok()?)
	}
}

impl CopyStrategy for Copier<Lua<'static>> {
	async fn copy(&self, src: &mut RwFile, dst: &mut RwFile, len: u64) -> io::Result<()> {
		self.copy_default(src, dst, len).await
	}
}

impl<'a> Lua<'a> {
	pub(super) async fn call<T>(&self, op: ProvideOp) -> ProvideResult<T>
	where
		T: FromLua + Send + 'static,
	{
		Runner::provide(ProvideJob::new(&self.service, op)).await
	}

	pub(super) fn check(url: impl AsUrl, file: File) -> io::Result<File> {
		let url = url.as_url();
		if file.loc() != url.loc() || file.spec() != url.spec() {
			return Err(io::Error::new(ErrorKind::InvalidData, "Lua VFS returned a different URL"));
		}

		Ok(file)
	}

	fn transfer(&self, op: ProvideOp) -> Transit {
		let (tx, rx) = mpsc::channel(20);
		let handle = tokio::spawn(Runner::provide_stream(ProvideJob::new(&self.service, op), tx));

		Transit::new(rx, handle)
	}

	pub(crate) async fn handles(&self, check: fn(Capabilities) -> bool) -> io::Result<bool> {
		Ok(!self.is_view() || check(self.capabilities().await?))
	}
}

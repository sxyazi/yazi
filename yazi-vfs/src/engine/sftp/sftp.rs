use std::{io::{self, ErrorKind}, sync::Arc};

use deadpool::managed::PoolError;
use tokio::io::AsyncWriteExt;
use typed_path::{UnixPath, UnixPathBuf};
use yazi_config::{VFS, vfs::ServiceSftp};
use yazi_fs::{engine::{Capabilities, DirReader, Engine, FileBuilder, FileHolder, Transit}, file::File, identity::Sameness, remover::Removal};
use yazi_sftp::{Operator, fs::Attrs};
use yazi_shared::{auth::AuthKind, path::{DynPath, PathBufDyn}, strand::AsStrand, url::{AsUrl, Url, UrlBuf, UrlCow, UrlLike}};
use yazi_shim::path::UnixPathExt;

use super::Stat;
use crate::engine::{RwFile, copier::{Copier, CopyStrategy, PER_CHUNK}, sftp::Conn};

pub struct Sftp<'a> {
	url:             Url<'a>,
	pub(super) path: &'a UnixPath,

	config: Arc<ServiceSftp>,
	pool:   deadpool::managed::Pool<Conn>,
}

impl AsUrl for Sftp<'_> {
	fn as_url(&self) -> Url<'_> { self.url }
}

impl UrlLike for Sftp<'_> {}

impl<'a> Engine for Sftp<'a> {
	type Demand = super::Demand;
	type File = super::RwFile;
	type Me<'b> = Sftp<'b>;
	type ReadDir = super::ReadDir;
	type UrlCow = UrlCow<'a>;

	async fn absolute(&self) -> io::Result<Self::UrlCow> {
		Ok(if let Some(u) = crate::engine::try_absolute_impl(self.url) {
			u
		} else {
			self.canonicalize().await?.into()
		})
	}

	async fn canonicalize(&self) -> io::Result<UrlBuf> {
		Ok(UrlBuf::Unix {
			loc:  self.op().await?.realpath(self.path).await?.into(),
			auth: self.config.auth.clone(),
		})
	}

	async fn capabilities(&self) -> io::Result<Capabilities> {
		Ok(Capabilities::for_kind(AuthKind::Sftp))
	}

	async fn prepare(
		&self,
		_from: Url<'_>,
		stat: yazi_fs::stat::Stat,
		force: bool,
	) -> io::Result<UrlBuf> {
		crate::engine::Prepare::prepare(self.url, stat, force).await
	}

	async fn casefold(&self) -> io::Result<UrlBuf> {
		let Some((parent, name)) = self.parent().zip(self.name()) else {
			return Ok(self.to_url());
		};

		if !self.lstat().await?.is_link() {
			return Ok(match self.canonicalize().await?.name() {
				Some(name) => parent.try_join(name)?,
				None => Err(io::Error::other("Cannot get filename"))?,
			});
		}

		let mut it = Self::new(parent).await?.read_dir().await?;
		let mut similar = None;
		while let Some(dent) = it.next().await? {
			let s = dent.name();
			if !name.eq_ignore_ascii_case(&s) {
				continue;
			} else if s == name {
				return Ok(dent.url());
			} else if similar.is_none() {
				similar = Some(s.into_owned());
			} else {
				return Err(io::ErrorKind::NotFound.into());
			}
		}

		similar.map(|n| parent.try_join(n)).transpose()?.ok_or(io::ErrorKind::NotFound.into())
	}

	async fn copy_from(
		&self,
		from: Url<'_>,
		attrs: yazi_fs::engine::Attrs,
		replace: bool,
	) -> io::Result<Transit> {
		let from = from.physical();
		if self.auth() != from.auth() {
			return Ok(Transit::unsupported());
		}

		Ok(Copier::<Sftp<'static>>::spawn(from.into(), self.to_url(), attrs, replace))
	}

	async fn copy_to(
		&self,
		to: Url<'_>,
		attrs: yazi_fs::engine::Attrs,
		replace: bool,
	) -> io::Result<Transit> {
		let to = to.physical();
		if self.auth() != to.auth() {
			return Ok(Transit::unsupported());
		}

		Ok(Copier::<Sftp<'static>>::spawn(self.to_url(), to.into(), attrs, replace))
	}

	async fn create_dir(&self) -> io::Result<()> {
		let op = self.op().await?;
		let result = op.mkdir(self.path, Attrs::default()).await;

		Ok(op.map_exists(self.path, result).await?)
	}

	async fn create_file(&self) -> io::Result<Self::File> {
		self.demand().write(true).create(true).truncate(true).open(self.as_url()).await
	}

	async fn create_file_new(&self) -> io::Result<Self::File> {
		self.demand().write(true).create_new(true).open(self.as_url()).await
	}

	async fn hardlink<P>(&self, to: P, follow: bool, force: bool) -> io::Result<()>
	where
		P: DynPath,
	{
		let to = to.dyn_path().as_unix()?;

		self.hardlink_imp(to, follow, force).await
	}

	async fn lstat(&self) -> io::Result<yazi_fs::stat::Stat> {
		let attrs = self.op().await?.lstat(self.path).await?;
		Ok(Stat::try_from((self.path.file_name().unwrap_or_default(), &attrs))?.0)
	}

	async fn new<'b>(url: Url<'b>) -> io::Result<Self::Me<'b>> {
		let Url::Unix { loc, auth } = url else {
			return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Not a SFTP URL: {url}")));
		};

		// OpenSSH rejects an empty OPENDIR path
		let path = if loc.is_empty() { UnixPath::new(".") } else { loc.as_inner() };
		let config: Arc<ServiceSftp> = VFS.service(auth)?;
		let pool = Conn::pool(config.clone());
		Ok(Self::Me { url, path, config, pool })
	}

	async fn read_dir(self) -> io::Result<Self::ReadDir> {
		Ok(Self::ReadDir {
			dir:    Arc::new(self.to_url()),
			reader: self.op().await?.read_dir(self.path).await?,
		})
	}

	async fn read_link(&self) -> io::Result<PathBufDyn> {
		Ok(self.op().await?.readlink(self.path).await?.into())
	}

	async fn reroute(&self) -> io::Result<File> {
		if self.is_absolute() {
			return Err(io::ErrorKind::Unsupported.into());
		}

		let url = self.canonicalize().await?;
		Self::new(url.as_url()).await?.file().await
	}

	async fn remove_dir(&self) -> io::Result<()> { Ok(self.op().await?.rmdir(self.path).await?) }

	async fn remove_dir_all(&self) -> io::Result<Removal> {
		Ok(crate::remover::Remover::spawn(self.to_url()))
	}

	async fn remove_file(&self) -> io::Result<()> { Ok(self.op().await?.remove(self.path).await?) }

	async fn rename<U>(&self, to: U) -> io::Result<UrlBuf>
	where
		U: AsUrl,
	{
		let to = to.as_url();
		let loc = to.loc().as_unix()?;

		let op = self.op().await?;
		match op.rename_posix(self.path, loc).await {
			Ok(()) => {}
			Err(yazi_sftp::Error::Unsupported) => Self::rename_fallback(&op, self.path, loc).await?,
			Err(e) => Err(e)?,
		}

		Ok(to.to_owned())
	}

	async fn same_entry(&self, other: Url<'_>) -> io::Result<Sameness> {
		crate::Identity::same_entry(self, other).await
	}

	async fn same_file(&self, other: Url<'_>) -> io::Result<Sameness> {
		crate::Identity::same_file(self, other).await
	}

	async fn set_attrs(&self, attrs: yazi_fs::engine::Attrs) -> io::Result<()> {
		let attrs = super::Attrs(attrs)
			.try_into()
			.map_err(|()| io::Error::new(io::ErrorKind::InvalidInput, "Cannot convert attributes"))?;

		Ok(self.op().await?.setstat(self.path, attrs).await?)
	}

	async fn stat(&self) -> io::Result<yazi_fs::stat::Stat> {
		let attrs = self.op().await?.stat(self.path).await?;
		Ok(Stat::try_from((self.path.file_name().unwrap_or_default(), &attrs))?.0)
	}

	async fn symlink_dir<S>(&self, original: S, force: bool) -> io::Result<()>
	where
		S: AsStrand,
	{
		self.symlink_file(original, force).await
	}

	async fn symlink_file<S>(&self, original: S, force: bool) -> io::Result<()>
	where
		S: AsStrand,
	{
		let original = UnixPath::new(original.as_strand().encoded_bytes());

		self.symlink(original, force).await
	}

	async fn trash(&self) -> io::Result<()> {
		Err(io::Error::new(io::ErrorKind::Unsupported, "Trash not supported"))
	}
}

impl CopyStrategy for Copier<Sftp<'static>> {
	async fn copy(&self, src: &mut RwFile, dst: &mut RwFile, len: u64) -> io::Result<()> {
		let (1.., RwFile::Sftp(from), RwFile::Sftp(to)) = (len, &*src, &*dst) else {
			return self.copy_default(src, dst, len).await;
		};

		for offset in (0..len).step_by(PER_CHUNK as usize) {
			let take = (len - offset).min(PER_CHUNK);
			match from.copy_data(to, offset, take).await.map_err(io::Error::from) {
				Err(e) if offset == 0 && e.kind() == ErrorKind::Unsupported => {
					return self.copy_default(src, dst, len).await;
				}
				r => r?,
			}
			self.advance(take);
		}

		dst.shutdown().await
	}
}

impl<'a> Sftp<'a> {
	pub(super) async fn op(&self) -> io::Result<deadpool::managed::Object<Conn>> {
		self.pool.get().await.map_err(|e| match e {
			PoolError::Timeout(_) => io::Error::new(io::ErrorKind::TimedOut, e.to_string()),
			PoolError::Backend(e) => e,
			e => io::Error::other(e.to_string()),
		})
	}

	pub(super) async fn resolve_entry(op: &Operator, path: &UnixPath) -> io::Result<UnixPathBuf> {
		let (parent, name) = path.pair().ok_or(ErrorKind::InvalidInput)?;
		let parent = op.realpath(parent.non_empty().unwrap_or(UnixPath::new("."))).await?;

		Ok(parent.join(name))
	}
}

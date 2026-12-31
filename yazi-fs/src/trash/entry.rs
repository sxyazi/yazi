#[cfg(trash_unix)]
use std::ffi::OsString;
use std::{ffi::OsStr, fs, io, ops::Deref, path::{Path, PathBuf}};

use mlua::{AnyUserData, ExternalResult, FromLua, IntoLua, Lua, UserData, UserDataFields, UserDataMethods, Value};
use tokio::task::spawn_blocking;
use yazi_binding::time::Time;
use yazi_shared::{path::{PathBufDyn, PathOpt}, strand::AsStrand, url::UrlBuf};
use yazi_shim::{fs::Error, mlua::CacheableFields};

use super::{TrashId, TrashStat};
use crate::{file::{File, FileExtra}, stat::{Stat, StatType}};

#[derive(Clone, Debug)]
pub struct TrashEntry {
	pub(super) id:       TrashId,
	pub(super) original: Option<PathBuf>,
	pub(super) backing:  PathBuf,
	pub(super) added_at: Option<Time>,
}

impl Deref for TrashEntry {
	type Target = TrashId;

	fn deref(&self) -> &Self::Target { &self.id }
}

impl TrashEntry {
	#[cfg(trash_unix)]
	pub(super) fn new(
		id: TrashId,
		backing: PathBuf,
		original: Option<PathBuf>,
		added_at: Option<Time>,
	) -> io::Result<Self> {
		let entry = Self { id, original, backing, added_at };
		entry
			.try_name()
			.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid trash item path"))?;
		Ok(entry)
	}

	#[cfg(trash_unix)]
	pub(super) fn top<T, B>(
		top: T,
		backing: B,
		original: Option<PathBuf>,
		added_at: Option<Time>,
	) -> io::Result<Self>
	where
		T: Into<PathBuf>,
		B: Into<PathBuf>,
	{
		Self::new(TrashId::new(top, PathBuf::new())?, backing.into(), original, added_at)
	}

	#[cfg(trash_unix)]
	pub(super) fn child(&self, name: OsString) -> io::Result<Self> {
		let original = self.original.as_ref().map(|original| original.join(&name));
		Self::new(self.id.child(&name)?, self.backing.join(&name), original, None)
	}

	fn key(&self) -> &OsStr { self.rel().file_name().unwrap_or(self.top().as_os_str()) }

	fn name(&self) -> &OsStr { self.try_name().expect("trash entry must have a name") }

	fn try_name(&self) -> Option<&OsStr> {
		self
			.rel()
			.file_name()
			.or_else(|| self.original.as_deref().and_then(Path::file_name))
			.or_else(|| self.backing.file_name())
	}

	pub(super) fn file_type(&self) -> io::Result<StatType> {
		Ok(fs::symlink_metadata(&self.backing)?.file_type().into())
	}

	fn stat(&self) -> io::Result<Stat> {
		Stat::from_trash(&self.backing, self.name()).map(|(stat, _)| stat)
	}

	pub(super) fn lstat(&self) -> io::Result<Stat> {
		Ok(Stat::new(self.name(), fs::symlink_metadata(&self.backing)?))
	}

	pub(super) fn file(&self, url: impl Into<UrlBuf>) -> io::Result<File> {
		let (stat, lstat) = Stat::from_trash(&self.backing, self.name())?;
		let link_to = if lstat.is_link() { fs::read_link(&self.backing).ok() } else { None };

		Ok(File {
			url: url.into(),
			stat,
			extra: FileExtra::from_backing(lstat, &self.backing)
				.with_link_to(link_to)
				.with_added_at(self.added_at),
		})
	}

	fn dummy(&self, url: UrlBuf) -> File {
		let file = File::from_dummy(url, self.file_type().ok());
		File { extra: FileExtra::from_added_at(file.lstat(), self.added_at), ..file }
	}
}

impl FromLua for TrashEntry {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		AnyUserData::from_lua(value, lua)?.take()
	}
}

impl UserData for TrashEntry {
	fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
		let mut fields = CacheableFields::new(fields);

		fields.add_cached_field("key", |lua, me| me.key().as_strand().into_lua(lua));
		fields.add_cached_field("top", |lua, me| me.top().as_strand().into_lua(lua));
		fields.add_cached_field("rel", |_, me| Ok(PathBufDyn::from(me.rel())));
		fields.add_cached_field("name", |lua, me| me.name().as_strand().into_lua(lua));
		fields.add_cached_field("original", |_, me| Ok(me.original.to_dyn_path()));
		fields.add_cached_field("backing", |_, me| Ok(PathBufDyn::from(&me.backing)));
	}

	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		methods.add_async_method("stat", |_, me, ()| async move {
			let me = me.clone();

			Ok(spawn_blocking(move || me.stat()).await.into_lua_err()?.map_err(Error::from))
		});
		methods.add_async_method("lstat", |_, me, ()| async move {
			let me = me.clone();

			Ok(spawn_blocking(move || me.lstat()).await.into_lua_err()?.map_err(Error::from))
		});
		methods.add_async_method("file", |_, me, url: UrlBuf| async move {
			let me = me.clone();

			Ok(spawn_blocking(move || me.file(url)).await.into_lua_err()?.map_err(Error::from))
		});
		methods.add_async_method("dummy", |_, me, url: UrlBuf| async move {
			let me = me.clone();

			spawn_blocking(move || me.dummy(url)).await.into_lua_err()
		});
	}
}

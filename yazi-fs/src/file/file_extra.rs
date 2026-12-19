use std::{path::{Path, PathBuf}, sync::Arc};

use mlua::{ExternalError, FromLua, Lua, Table, Value};
use serde::{Deserialize, Serialize};
use serde_with::{TryFromInto, serde_as};
use yazi_binding::time::Time;
use yazi_shared::path::{PathBufDyn, PathDyn, PathOpt};

use crate::stat::{Stat, StatKind};

#[repr(transparent)]
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "FileExtraInner")]
pub struct FileExtra(Option<Arc<FileExtraInner>>);

#[serde_as]
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(super) struct FileExtraInner {
	pub(super) lstat:    Stat,
	pub(super) link_to:  Option<PathBufDyn>,
	#[serde_as(as = "Option<TryFromInto<PathBufDyn>>")]
	pub(super) backing:  Option<PathBuf>,
	pub(super) added_at: Option<Time>,
}

impl From<FileExtraInner> for FileExtra {
	#[inline]
	fn from(inner: FileExtraInner) -> Self {
		let keep = inner.lstat.is_link()
			|| inner.link_to.is_some()
			|| inner.backing.is_some()
			|| inner.added_at.is_some();

		Self(keep.then(|| Arc::new(inner)))
	}
}

impl FileExtra {
	#[inline]
	pub fn new(lstat: Stat) -> Self { FileExtraInner { lstat, ..Default::default() }.into() }

	pub(crate) fn from_backing(lstat: Stat, backing: impl Into<PathBuf>) -> Self {
		FileExtraInner { lstat, backing: Some(backing.into()), ..Default::default() }.into()
	}

	pub(crate) fn from_added_at(lstat: Stat, added_at: Option<Time>) -> Self {
		FileExtraInner { lstat, added_at, ..Default::default() }.into()
	}

	#[inline]
	pub fn with_link_to(mut self, link_to: impl PathOpt) -> Self {
		let link_to = link_to.into_dyn_path();

		if link_to.is_some() {
			let inner = self.0.as_mut().expect("link target requires retained lstat");
			Arc::make_mut(inner).link_to = link_to;
		}
		self
	}

	pub(crate) fn with_added_at(mut self, added_at: Option<Time>) -> Self {
		if added_at.is_some() {
			let inner = self.0.as_mut().expect("added_at requires retained lstat");
			Arc::make_mut(inner).added_at = added_at;
		}
		self
	}

	#[inline]
	pub(super) fn as_ref(&self) -> Option<&FileExtraInner> { self.0.as_deref() }

	#[inline]
	pub(super) fn lstat(&self) -> Option<Stat> { Some(self.as_ref()?.lstat) }

	#[inline]
	pub fn link_to(&self) -> Option<PathDyn<'_>> { self.as_ref()?.link_to.as_dyn_path() }

	#[inline]
	pub fn added_at(&self) -> Option<Time> { self.as_ref()?.added_at }

	#[inline]
	pub fn backing(&self) -> Option<&Path> { self.as_ref()?.backing.as_deref() }
}

impl TryFrom<Table> for FileExtra {
	type Error = mlua::Error;

	fn try_from(value: Table) -> Result<Self, Self::Error> {
		let lstat: Stat = value.raw_get("lstat")?;
		if lstat.kind.contains(StatKind::FOLLOW) {
			return Err("File requires unfollowed metadata in `lstat`".into_lua_err());
		}

		Ok(Self::from(FileExtraInner {
			lstat,
			link_to: value.raw_get("link_to")?,
			backing: value
				.raw_get::<Option<PathBufDyn>>("backing")?
				.map(PathBufDyn::into_os)
				.transpose()?,
			added_at: value.raw_get("added_at")?,
		}))
	}
}

impl FromLua for FileExtra {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		Table::from_lua(value, lua)?.try_into()
	}
}

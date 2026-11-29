use std::{fs::Metadata, time::{Duration, SystemTime}};

use mlua::{FromLua, IntoLua, Lua, Table, Value};
use yazi_binding::time::Time;

use crate::stat::{Stat, StatMode};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Attrs {
	pub mode:  Option<StatMode>,
	pub atime: Option<Time>,
	pub btime: Option<Time>,
	pub mtime: Option<Time>,
}

impl From<Stat> for Attrs {
	fn from(value: Stat) -> Self {
		Self { mode: Some(value.mode), atime: value.atime, btime: value.btime, mtime: value.mtime }
	}
}

impl From<StatMode> for Attrs {
	fn from(mode: StatMode) -> Self { Self { mode: Some(mode), ..Default::default() } }
}

impl TryFrom<Attrs> for std::fs::FileTimes {
	type Error = ();

	fn try_from(value: Attrs) -> Result<Self, Self::Error> {
		if !value.has_times() {
			return Err(());
		}

		let mut t = Self::new();
		if let Some(atime) = value.atime {
			t = t.set_accessed(atime.into());
		}

		#[cfg(target_os = "macos")]
		if let Some(btime) = value.btime {
			use std::os::macos::fs::FileTimesExt;
			t = t.set_created(btime.into());
		}

		#[cfg(windows)]
		if let Some(btime) = value.btime {
			use std::os::windows::fs::FileTimesExt;
			t = t.set_created(btime.into());
		}

		if let Some(mtime) = value.mtime {
			t = t.set_modified(mtime.into());
		}

		Ok(t)
	}
}

impl TryFrom<Attrs> for std::fs::Permissions {
	type Error = ();

	fn try_from(_value: Attrs) -> Result<Self, Self::Error> {
		#[cfg(unix)]
		if let Some(mode) = _value.mode {
			return Ok(mode.into());
		}

		Err(())
	}
}

impl TryFrom<Table> for Attrs {
	type Error = mlua::Error;

	fn try_from(t: Table) -> Result<Self, Self::Error> {
		Ok(Self {
			mode:  t.raw_get::<Option<u16>>("mode")?.map(StatMode::try_from).transpose()?,
			atime: t.raw_get("atime")?,
			btime: t.raw_get("btime")?,
			mtime: t.raw_get("mtime")?,
		})
	}
}

impl Attrs {
	fn has_times(self) -> bool {
		self.atime.is_some()
			|| self.mtime.is_some()
			|| (self.btime.is_some() && cfg!(any(target_os = "macos", target_os = "windows")))
	}

	pub fn times_differ(self, meta: &Metadata) -> bool {
		[
			(self.atime, meta.accessed()),
			(self.mtime, meta.modified()),
			#[cfg(any(target_os = "macos", target_os = "windows"))]
			(self.btime, meta.created()),
		]
		.into_iter()
		.any(|(a, b)| a.is_some_and(|t| b.ok() != Some(SystemTime::from(t))))
	}

	pub fn atime_dur(self) -> Option<Duration> { self.atime?.try_into().ok() }

	pub fn mtime_dur(self) -> Option<Duration> { self.mtime?.try_into().ok() }
}

impl FromLua for Attrs {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		match value {
			Value::Nil => Ok(Self::default()),
			_ => Table::from_lua(value, lua)?.try_into(),
		}
	}
}

impl IntoLua for Attrs {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> {
		lua
			.create_table_from([
				("mode", self.mode.map(|m| m.bits()).into_lua(lua)?),
				("atime", self.atime.into_lua(lua)?),
				("btime", self.btime.into_lua(lua)?),
				("mtime", self.mtime.into_lua(lua)?),
			])?
			.into_lua(lua)
	}
}

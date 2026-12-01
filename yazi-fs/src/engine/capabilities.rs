use std::ops::RangeInclusive;

use mlua::{BorrowedBytes, ExternalError, FromLua, Lua, Table, Value};
use yazi_shared::auth::AuthKind;
use yazi_shim::bytes::BytesExt;

#[derive(Clone, Copy, Debug, Default)]
pub struct Capabilities {
	pub absolute:         bool,
	pub canonicalize:     bool,
	pub casefold:         bool,
	pub copy_from:        bool,
	pub copy_to:          bool,
	pub create_dir:       bool,
	pub create_dir_all:   bool,
	pub create_file:      bool,
	pub create_file_new:  bool,
	pub domains:          bool,
	pub file:             bool,
	pub hardlink:         bool,
	pub lstat:            bool,
	pub move_from:        bool,
	pub move_to:          bool,
	pub open:             bool,
	pub prepare:          bool,
	pub read_dir:         bool,
	pub read_link:        bool,
	pub remove_dir:       bool,
	pub remove_dir_all:   bool,
	pub remove_dir_clean: bool,
	pub remove_file:      bool,
	pub rename:           bool,
	pub reroute:          u8,
	pub revalidate:       bool,
	pub same_entry:       bool,
	pub same_file:        bool,
	pub set_attrs:        bool,
	pub stat:             bool,
	pub symlink_dir:      bool,
	pub symlink_file:     bool,
	pub trash:            bool,
}

impl Capabilities {
	fn all() -> Self {
		Self {
			absolute:         true,
			canonicalize:     true,
			casefold:         true,
			copy_from:        true,
			copy_to:          true,
			create_dir:       true,
			create_dir_all:   true,
			create_file:      true,
			create_file_new:  true,
			domains:          false,
			file:             true,
			hardlink:         true,
			lstat:            true,
			move_from:        false,
			move_to:          false,
			open:             true,
			prepare:          false,
			read_dir:         true,
			read_link:        true,
			remove_dir:       true,
			remove_dir_all:   true,
			remove_dir_clean: true,
			remove_file:      true,
			rename:           true,
			reroute:          0b11,
			revalidate:       true,
			same_entry:       true,
			same_file:        true,
			set_attrs:        true,
			stat:             true,
			symlink_dir:      true,
			symlink_file:     true,
			trash:            true,
		}
	}

	fn set(&mut self, name: &[u8], value: u8) -> mlua::Result<()> {
		let get = |range: RangeInclusive<u8>| {
			if range.contains(&value) {
				Ok(value)
			} else {
				Err(format!("capability `{}` must be in {range:?}", name.display()).into_lua_err())
			}
		};

		match name {
			b"absolute" => self.absolute = get(0..=1)? != 0,
			b"canonicalize" => self.canonicalize = get(0..=1)? != 0,
			b"casefold" => self.casefold = get(0..=1)? != 0,
			b"copy_from" => self.copy_from = get(0..=1)? != 0,
			b"copy_to" => self.copy_to = get(0..=1)? != 0,
			b"create_dir" => self.create_dir = get(0..=1)? != 0,
			b"create_dir_all" => self.create_dir_all = get(0..=1)? != 0,
			b"create_file" => self.create_file = get(0..=1)? != 0,
			b"create_file_new" => self.create_file_new = get(0..=1)? != 0,
			b"domains" => self.domains = get(0..=1)? != 0,
			b"file" => self.file = get(0..=1)? != 0,
			b"hardlink" => self.hardlink = get(0..=1)? != 0,
			b"lstat" => self.lstat = get(0..=1)? != 0,
			b"move_from" => self.move_from = get(0..=1)? != 0,
			b"move_to" => self.move_to = get(0..=1)? != 0,
			b"open" => self.open = get(0..=1)? != 0,
			b"prepare" => self.prepare = get(0..=1)? != 0,
			b"read_dir" => self.read_dir = get(0..=1)? != 0,
			b"read_link" => self.read_link = get(0..=1)? != 0,
			b"remove_dir" => self.remove_dir = get(0..=1)? != 0,
			b"remove_dir_all" => self.remove_dir_all = get(0..=1)? != 0,
			b"remove_dir_clean" => self.remove_dir_clean = get(0..=1)? != 0,
			b"remove_file" => self.remove_file = get(0..=1)? != 0,
			b"rename" => self.rename = get(0..=1)? != 0,
			b"reroute" => self.reroute = get(0..=3)?,
			b"revalidate" => self.revalidate = get(0..=1)? != 0,
			b"same_entry" => self.same_entry = get(0..=1)? != 0,
			b"same_file" => self.same_file = get(0..=1)? != 0,
			b"set_attrs" => self.set_attrs = get(0..=1)? != 0,
			b"stat" => self.stat = get(0..=1)? != 0,
			b"symlink_dir" => self.symlink_dir = get(0..=1)? != 0,
			b"symlink_file" => self.symlink_file = get(0..=1)? != 0,
			b"trash" => self.trash = get(0..=1)? != 0,
			_ => return Err(format!("unknown capability `{}`", name.display()).into_lua_err()),
		}
		Ok(())
	}

	pub fn for_kind(kind: AuthKind) -> Self {
		let mut caps = Self::all();

		match kind {
			AuthKind::Regular => {
				caps.move_from = true;
				caps.move_to = true;
				caps.prepare = true;
				caps.reroute = 0;
				caps
			}
			AuthKind::Sftp => {
				caps.prepare = true;
				caps.reroute = 0b01;
				caps.trash = false;
				caps
			}
			AuthKind::Mount | AuthKind::Hub | AuthKind::Scope => {
				caps.copy_from = false;
				caps.hardlink = false;
				caps.same_entry = false;
				caps.same_file = false;
				caps.symlink_dir = false;
				caps.symlink_file = false;
				caps.trash = false;
				caps
			}
			AuthKind::View => Self::default(),
		}
	}

	#[inline]
	pub fn has_symlink(self) -> bool { self.symlink_dir || self.symlink_file }
}

impl FromLua for Capabilities {
	fn from_lua(value: Value, lua: &Lua) -> mlua::Result<Self> {
		let mut caps = Self::default();
		for pair in Table::from_lua(value, lua)?.pairs::<BorrowedBytes, u8>() {
			let (name, value) = pair?;
			caps.set(&name, value)?;
		}

		Ok(caps)
	}
}

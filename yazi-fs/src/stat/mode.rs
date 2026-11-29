use std::ops::Deref;

use anyhow::{anyhow, bail};
use bitflags::bitflags;
use mlua::{IntoLua, Lua, Value};
use serde::{Deserialize, Serialize};

use crate::stat::StatType;

bitflags! {
	#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
	pub struct StatMode: u16 {
		// File type
		const T_MASK   = 0b1111_0000_0000_0000;
		const T_SOCK   = 0b1100_0000_0000_0000;
		const T_LINK   = 0b1010_0000_0000_0000;
		const T_FILE   = 0b1000_0000_0000_0000;
		const T_BLOCK  = 0b0110_0000_0000_0000;
		const T_DIR    = 0b0100_0000_0000_0000;
		const T_CHAR   = 0b0010_0000_0000_0000;
		const T_FIFO   = 0b0001_0000_0000_0000;
		// Special
		const S_SUID   = 0b0000_1000_0000_0000;
		const S_SGID   = 0b0000_0100_0000_0000;
		const S_STICKY = 0b0000_0010_0000_0000;
		// User
		const U_MASK   = 0b0000_0001_1100_0000;
		const U_READ   = 0b0000_0001_0000_0000;
		const U_WRITE  = 0b0000_0000_1000_0000;
		const U_EXEC   = 0b0000_0000_0100_0000;
		// Group
		const G_MASK   = 0b0000_0000_0011_1000;
		const G_READ   = 0b0000_0000_0010_0000;
		const G_WRITE  = 0b0000_0000_0001_0000;
		const G_EXEC   = 0b0000_0000_0000_1000;
		// Others
		const O_MASK   = 0b0000_0000_0000_0111;
		const O_READ   = 0b0000_0000_0000_0100;
		const O_WRITE  = 0b0000_0000_0000_0010;
		const O_EXEC   = 0b0000_0000_0000_0001;
	}
}

impl Deref for StatMode {
	type Target = StatType;

	#[inline]
	fn deref(&self) -> &Self::Target {
		match *self & Self::T_MASK {
			Self::T_FILE => &StatType::File,
			Self::T_DIR => &StatType::Dir,
			Self::T_LINK => &StatType::Link,
			Self::T_BLOCK => &StatType::Block,
			Self::T_CHAR => &StatType::Char,
			Self::T_SOCK => &StatType::Sock,
			Self::T_FIFO => &StatType::FIFO,
			_ => &StatType::Unknown,
		}
	}
}

impl TryFrom<u16> for StatMode {
	type Error = anyhow::Error;

	fn try_from(value: u16) -> Result<Self, Self::Error> {
		let me = Self::from_bits(value).ok_or_else(|| anyhow!("invalid file mode: {value:04o}"))?;
		match me & Self::T_MASK {
			Self::T_FILE
			| Self::T_DIR
			| Self::T_LINK
			| Self::T_BLOCK
			| Self::T_CHAR
			| Self::T_SOCK
			| Self::T_FIFO => Ok(me),
			_ => bail!("invalid file type: {value:04o}"),
		}
	}
}

#[cfg(unix)]
impl From<StatMode> for std::fs::Permissions {
	fn from(value: StatMode) -> Self {
		use std::os::unix::fs::PermissionsExt;

		Self::from_mode(value.bits() as _)
	}
}

impl StatMode {
	/// Clears setuid and setgid while preserving all other bits.
	#[inline]
	pub const fn without_setid(self) -> Self { self.difference(Self::S_SUID.union(Self::S_SGID)) }

	// Convert a file mode to a string representation
	#[cfg(unix)]
	#[allow(clippy::collapsible_else_if)]
	pub(crate) fn permissions(self, dummy: bool) -> [u8; 10] {
		let mut s = *b"-?????????";

		// File type
		s[0] = match *self {
			StatType::Dir => b'd',
			StatType::Link => b'l',
			StatType::Block => b'b',
			StatType::Char => b'c',
			StatType::Sock => b's',
			StatType::FIFO => b'p',
			_ => b'-',
		};
		if dummy {
			return s;
		}

		// User
		s[1] = if self.contains(Self::U_READ) { b'r' } else { b'-' };
		s[2] = if self.contains(Self::U_WRITE) { b'w' } else { b'-' };
		s[3] = if self.contains(Self::U_EXEC) {
			if self.contains(Self::S_SUID) { b's' } else { b'x' }
		} else {
			if self.contains(Self::S_SUID) { b'S' } else { b'-' }
		};

		// Group
		s[4] = if self.contains(Self::G_READ) { b'r' } else { b'-' };
		s[5] = if self.contains(Self::G_WRITE) { b'w' } else { b'-' };
		s[6] = if self.contains(Self::G_EXEC) {
			if self.contains(Self::S_SGID) { b's' } else { b'x' }
		} else {
			if self.contains(Self::S_SGID) { b'S' } else { b'-' }
		};

		// Others
		s[7] = if self.contains(Self::O_READ) { b'r' } else { b'-' };
		s[8] = if self.contains(Self::O_WRITE) { b'w' } else { b'-' };
		s[9] = if self.contains(Self::O_EXEC) {
			if self.contains(Self::S_STICKY) { b't' } else { b'x' }
		} else {
			if self.contains(Self::S_STICKY) { b'T' } else { b'-' }
		};

		s
	}

	pub(super) fn from_bare(r#type: StatType) -> Self {
		match r#type {
			StatType::File => Self::T_FILE,
			StatType::Dir => Self::T_DIR,
			StatType::Link => Self::T_LINK,
			StatType::Block => Self::T_BLOCK,
			StatType::Char => Self::T_CHAR,
			StatType::Sock => Self::T_SOCK,
			StatType::FIFO => Self::T_FIFO,
			StatType::Unknown => Self::empty(),
		}
	}
}

impl StatMode {
	// TODO: deprecate
	#[inline]
	pub const fn is_exec(self) -> bool { self.contains(Self::U_EXEC) }

	#[inline]
	pub const fn is_sticky(self) -> bool { self.contains(Self::S_STICKY) }
}

impl IntoLua for StatMode {
	fn into_lua(self, lua: &Lua) -> mlua::Result<Value> { self.bits().into_lua(lua) }
}

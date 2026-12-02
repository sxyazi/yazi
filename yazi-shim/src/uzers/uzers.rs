use std::{ffi::{OsStr, OsString}, io, path::PathBuf, sync::OnceLock};

use ::tokio::task::spawn_blocking;

#[cfg(unix)]
static USERS_CACHE: crate::cell::RoCell<::uzers::UsersCache> = crate::cell::RoCell::new();

pub struct Uzers;

impl Uzers {
	#[cfg(unix)]
	pub(crate) fn init() { USERS_CACHE.with(<_>::default); }

	#[cfg(unix)]
	pub fn uid() -> u32 {
		use ::uzers::Users;
		USERS_CACHE.get_current_uid()
	}

	pub fn uid_or_zero() -> u32 { yazi_macro::unix_either!(Self::uid(), 0) }

	#[cfg(unix)]
	pub fn gid() -> u32 {
		use ::uzers::Groups;
		USERS_CACHE.get_current_gid()
	}

	pub async fn all_users() -> io::Result<&'static [OsString]> {
		static USERS: OnceLock<Vec<OsString>> = OnceLock::new();

		if let Some(users) = USERS.get() {
			return Ok(users);
		}

		Ok(
			spawn_blocking(|| {
				USERS.get_or_init(|| {
					let mut users = Self::all_users_imp();
					users.sort_unstable();
					users.dedup();
					users
				})
			})
			.await?,
		)
	}

	#[cfg(unix)]
	pub fn user_name(uid: Option<u32>) -> Option<std::ffi::OsString> {
		use ::uzers::Users;
		USERS_CACHE.get_user_by_uid(uid.unwrap_or_else(Self::uid)).map(|u| u.name().to_owned())
	}

	pub fn user_home(name: Option<&OsStr>) -> Option<PathBuf> {
		match name {
			Some(name) => Self::user_home_imp(name),
			None => dirs::home_dir().filter(|p| p.is_absolute()),
		}
	}

	#[cfg(unix)]
	pub fn group_name(gid: Option<u32>) -> Option<std::ffi::OsString> {
		use ::uzers::Groups;
		USERS_CACHE.get_group_by_gid(gid.unwrap_or_else(Self::gid)).map(|g| g.name().to_owned())
	}
}

use std::{ffi::{OsStr, OsString}, path::PathBuf};

use ::uzers::{all_users, get_user_by_name, os::unix::UserExt};

use crate::{OptionExt, Uzers};

impl Uzers {
	pub fn user_home_imp(name: &OsStr) -> Option<PathBuf> {
		get_user_by_name(name).as_ref().map(UserExt::home_dir).filter(|p| p.is_absolute()).owned()
	}

	pub(super) fn all_users_imp() -> Vec<OsString> {
		// SAFETY: all_users() initializes the cache once, serializing passwd enumeration.
		unsafe { all_users() }.map(|user| user.name().to_owned()).collect()
	}
}

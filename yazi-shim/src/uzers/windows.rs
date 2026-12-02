use std::{ffi::{OsStr, OsString}, os::windows::ffi::OsStringExt, path::PathBuf, ptr};

use windows::{Win32::Foundation::HLOCAL, core::Owned};
use windows_registry::{Key, LOCAL_MACHINE};
use windows_sys::{Win32::{Foundation::{ERROR_MORE_DATA, ERROR_SUCCESS, MAX_PATH}, Security::{Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW}, LookupAccountNameW, LookupAccountSidW, SECURITY_MAX_SID_SIZE, SidTypeUser}, System::Registry::{RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW}}, core::w};

use crate::{ToWide, Uzers, bool_some};

impl Uzers {
	pub fn user_home_imp(name: &OsStr) -> Option<PathBuf> {
		if name.as_encoded_bytes().contains(&0) {
			return None;
		}

		let mut sid = [0u32; SECURITY_MAX_SID_SIZE as usize / size_of::<u32>()];
		let mut size = size_of_val(&sid) as u32;
		let mut domain = [0u16; 256];
		let mut domain_len = domain.len() as u32;
		let mut kind = 0;
		bool_some(unsafe {
			LookupAccountNameW(
				ptr::null(),
				name.to_wide().as_ptr(),
				sid.as_mut_ptr().cast(),
				&mut size,
				domain.as_mut_ptr(),
				&mut domain_len,
				&mut kind,
			)
		})?;

		if kind != SidTypeUser {
			return None;
		}

		let mut text = ptr::null_mut();
		bool_some(unsafe { ConvertSidToStringSidW(sid.as_mut_ptr().cast(), &mut text) })?;

		let _sid = unsafe { Owned::new(HLOCAL(text.cast())) };
		profile_home(text)
	}

	pub(super) fn all_users_imp() -> Vec<OsString> {
		let Some(profiles) = profiles() else { return vec![] };
		let Ok(keys) = profiles.keys() else { return vec![] };

		let mut users = vec![];
		let (mut name, mut domain) = ([0u16; 257], [0u16; 256]);
		for key in keys {
			let mut sid = ptr::null_mut();
			if unsafe { ConvertStringSidToSidW(key.to_wide().as_ptr(), &mut sid) } == 0 {
				continue;
			}
			let _sid = unsafe { Owned::new(HLOCAL(sid)) };

			let (mut len, mut domain_len) = (name.len() as u32, domain.len() as u32);
			let mut kind = 0;
			let ok = unsafe {
				LookupAccountSidW(
					ptr::null(),
					sid,
					name.as_mut_ptr(),
					&mut len,
					domain.as_mut_ptr(),
					&mut domain_len,
					&mut kind,
				)
			};

			if ok != 0 && kind == SidTypeUser {
				users.push(OsString::from_wide(&name[..len as usize]));
			}
		}

		users
	}
}

fn profiles() -> Option<Key> {
	LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList").ok()
}

fn profile_home(sid: *const u16) -> Option<PathBuf> {
	let profiles = profiles()?;

	// RegGetValueW expands environment variables in REG_EXPAND_SZ values.
	let mut path = vec![0u16; MAX_PATH as usize];
	loop {
		let mut size = size_of_val(path.as_slice()) as u32;
		match unsafe {
			RegGetValueW(
				profiles.as_raw(),
				sid,
				w!("ProfileImagePath"),
				RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
				ptr::null_mut(),
				path.as_mut_ptr().cast(),
				&mut size,
			)
		} {
			ERROR_SUCCESS => break,
			ERROR_MORE_DATA => path.resize((size as usize).div_ceil(size_of::<u16>()), 0),
			_ => return None,
		}
	}

	let end = path.iter().position(|&c| c == 0)?;
	let path = PathBuf::from(OsString::from_wide(&path[..end]));
	path.is_absolute().then_some(path)
}

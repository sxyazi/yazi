use std::{env, ffi::OsString};

use anyhow::Result;
use windows_registry::{CURRENT_USER, HSTRING, Value};

const SHELL: &str = r"Software\Classes\Directory\shell";
const VERB: &str = "Yazi.Open";
const DELETE: u32 = 0x0001_0000;

pub(super) struct Association;

impl Association {
	pub(super) fn enable() -> Result<()> {
		let command = Self::command()?;

		let verbs = CURRENT_USER.create(SHELL)?;
		let verb = verbs.create(VERB)?;

		match Self::optional(verbs.get_value(""))? {
			Some(old) if !Self::is_ours(old.clone()) => verb.set_value("Previous", &old)?,
			Some(_) => {}
			None => _ = Self::optional(verb.remove_value("Previous"))?,
		}

		verb.set_string("", "Open in Yazi")?;
		verb.create("command")?.set_hstring("", &command)?;
		Ok(verbs.set_string("", VERB)?)
	}

	pub(super) fn disable() -> Result<()> {
		let verbs = CURRENT_USER.options().read().write().access(DELETE).open(SHELL);
		let Some(verbs) = Self::optional(verbs)? else { return Ok(()) };

		if Self::optional(verbs.get_value(""))?.is_some_and(Self::is_ours) {
			match Self::optional(verbs.open(VERB).and_then(|v| v.get_value("Previous")))? {
				Some(old) if !Self::is_ours(old.clone()) => verbs.set_value("", &old)?,
				_ => verbs.remove_value("")?,
			}
		}

		Self::optional(verbs.remove_tree(VERB))?;
		Ok(())
	}

	pub(super) fn is_enabled() -> Result<bool> {
		let verbs = Self::optional(CURRENT_USER.open(SHELL))?;
		Ok(verbs.is_some_and(|k| k.get_value("").is_ok_and(Self::is_ours)))
	}

	fn command() -> Result<HSTRING> {
		let mut s = OsString::from("\"");
		s.push(env::current_exe()?);
		s.push(r#"" desktop open -- "%1\.""#);
		Ok(s.into())
	}

	fn is_ours(value: Value) -> bool {
		String::try_from(value).is_ok_and(|s| s.eq_ignore_ascii_case(VERB))
	}

	fn optional<T>(result: windows_registry::Result<T>) -> windows_registry::Result<Option<T>> {
		match result {
			Err(e) if e.code().0 as u32 == 0x80070002 => Ok(None),
			r => r.map(Some),
		}
	}
}

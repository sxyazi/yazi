use std::path::PathBuf;

use yazi_shared::{loc::LocBuf, url::{AsUrl, UrlBuf, UrlCow, UrlLike}};

use crate::{CWD, path::expand_home};

pub fn try_absolute<'a, U>(url: U) -> Option<UrlCow<'a>>
where
	U: Into<UrlCow<'a>>,
{
	try_absolute_impl(url.into())
}

fn try_absolute_impl<'a>(url: UrlCow<'a>) -> Option<UrlCow<'a>> {
	if !url.auth().is_local() {
		return None;
	}

	let path = url.loc().as_os().expect("must be a local path");
	let b = path.as_os_str().as_encoded_bytes();

	let loc = if cfg!(windows) && b.len() == 2 && b[1] == b':' && b[0].is_ascii_alphabetic() {
		LocBuf::<PathBuf>::with(
			format!(r"{}:\", b[0].to_ascii_uppercase() as char).into(),
			if url.has_base() { 0 } else { 2 },
			if url.has_trail() { 0 } else { 2 },
		)
		.expect("Loc from drive letter")
	} else if let Some(loc) = expand_home(&url) {
		loc
	} else if !url.is_absolute() {
		LocBuf::<PathBuf>::with(
			CWD.path().join(path),
			url.uri().components().count(),
			url.urn().components().count(),
		)
		.expect("Loc from relative path")
	} else {
		return Some(url);
	};

	Some(UrlBuf::Os { loc, auth: url.as_url().auth().clone() }.into())
}

use std::borrow::Cow;

pub fn escape_os_bytes(b: &[u8]) -> Cow<'_, [u8]> {
	let mut buf = Vec::with_capacity(b.len() + 2);
	escape_os_bytes_into(b, &mut buf);
	buf.into()
}

pub fn escape_os_bytes_into(b: &[u8], buf: &mut Vec<u8>) {
	let quote = needs_quotes(b);

	if quote {
		buf.push(b'"');
	}

	// Loop through the string, escaping `\` only if followed by `"`.
	// And escaping `"` by doubling them.
	let mut backslashes: usize = 0;
	for &c in b {
		if c == b'\\' {
			backslashes += 1;
		} else {
			if c == b'"' {
				buf.extend((0..backslashes).map(|_| b'\\'));
				buf.push(b'"');
			} else if c == b'%' {
				buf.extend_from_slice(b"%%cd:~,");
			} else if c == b'\r' || c == b'\n' {
				buf.extend_from_slice(b"%=%");
				backslashes = 0;
				continue;
			}
			backslashes = 0;
		}
		buf.push(c);
	}

	if quote {
		buf.extend((0..backslashes).map(|_| b'\\'));
		buf.push(b'"');
	}
}

fn needs_quotes(arg: &[u8]) -> bool {
	static UNQUOTED: &[u8] = br"#$*+-./:?@\_";

	if arg.is_empty() || arg.last() == Some(&b'\\') {
		return true;
	}

	for c in arg {
		if c.is_ascii_control() {
			return true;
		} else if c.is_ascii() && !(c.is_ascii_alphanumeric() || UNQUOTED.contains(c)) {
			return true;
		}
	}
	false
}

#[cfg(windows)]
pub fn split(s: &str) -> std::io::Result<Vec<String>> {
	use yazi_shim::ToWide;

	split_wide(&s.to_wide())
}

#[cfg(windows)]
fn split_wide(s: &[u16]) -> std::io::Result<Vec<String>> {
	use windows::{Win32::{Foundation::HLOCAL, UI::Shell::CommandLineToArgvW}, core::{Owned, PCWSTR}};

	let mut argc = 0;
	let argv_p = unsafe { CommandLineToArgvW(PCWSTR(s.as_ptr()), &mut argc) };
	if argv_p.is_null() {
		return Err(std::io::Error::last_os_error());
	}

	let _argv = unsafe { Owned::new(HLOCAL(argv_p.cast())) };
	let argv = unsafe { std::slice::from_raw_parts(argv_p, argc as usize) };
	Ok(argv.iter().map(|arg| String::from_utf16_lossy(unsafe { arg.as_wide() })).collect())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn test_escape_os_bytes() {
		let cases: &[(&[u8], &[u8])] = &[
			// Empty string
			(b"", br#""""#),
			(br#""""#, br#""""""""#),
			// No escaping needed
			(b"--aaa=bbb-ccc", br#""--aaa=bbb-ccc""#),
			// Paths with spaces
			(br#"\path\to\my documents\"#, br#""\path\to\my documents\\""#),
			// Strings with quotes
			(br#"--features="default""#, br#""--features=""default""""#),
			// Nested quotes
			(br#""--features=\"default\"""#, br#""""--features=\\""default\\""""""#),
			// Complex command
			(b"linker=gcc -L/foo -Wl,bar", br#""linker=gcc -L/foo -Wl,bar""#),
			// Variable expansion
			(b"%APPDATA%.txt", br#""%%cd:~,%APPDATA%%cd:~,%.txt""#),
			// Unicode characters
			("이것은 테스트".as_bytes(), r#""이것은 테스트""#.as_bytes()),
		];

		for &(input, expected) in cases {
			let escaped = escape_os_bytes(input);
			assert_eq!(escaped, expected, "Failed to escape: {:?}", String::from_utf8_lossy(input));
		}
	}

	#[cfg(windows)]
	#[test]
	fn test_escape_os_bytes_wtf8() {
		use std::{ffi::OsString, os::windows::ffi::OsStringExt};

		use yazi_shim::wtf8::{AsWtf8, FromWtf8Vec};

		#[rustfmt::skip]
		let cases: &[(OsString, OsString)] = &[
			// Surrogate pairs and special characters
			(
				OsString::from_wide(&[0x1055, 0x006e, 0x0069, 0x0063, 0x006f, 0x0064, 0x0065]),
				OsString::from_wide(&[0x1055, 0x006e, 0x0069, 0x0063, 0x006f, 0x0064, 0x0065]),
			),
			// Surrogate pair with quotes
			(
				OsString::from_wide(&[0xd801, 0x006e, 0x0069, 0x0063, 0x006f, 0x0064, 0x0065]),
				OsString::from_wide(&[0xd801, 0x006e, 0x0069, 0x0063, 0x006f, 0x0064, 0x0065]),
			),
		];

		for (input, expected) in cases {
			let escaped = OsString::from_wtf8_vec(escape_os_bytes(input.as_wtf8()).into_owned()).unwrap();
			assert_eq!(&escaped, expected, "Failed to escape: {:?}", input.to_string_lossy());
		}
	}
}

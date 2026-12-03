use std::{borrow::Cow, path::is_separator};

#[derive(Clone, Copy, clap::ValueEnum, Eq, PartialEq)]
pub enum Shell {
	Bash,
	Elvish,
	Fish,
	Nu,
	#[value(name = "powershell")]
	PowerShell,
	Zsh,
}

impl Shell {
	pub(super) fn format_value(self, s: &str) -> Cow<'_, str> {
		match self {
			Self::Zsh => s.replace('\\', "\\\\").replace(':', "\\:").into(),
			Self::Nu if Self::nu_needs_quotes(s) => format!("{s:?}").into(),
			_ => s.into(),
		}
	}

	pub(super) fn rejects_control_chars(self, s: &str) -> bool {
		self != Self::Nu && s.chars().any(char::is_control)
	}

	fn nu_needs_quotes(s: &str) -> bool {
		s.is_empty()
			|| s.starts_with('$')
			|| s.contains(['\'', '"', '`', '#', '(', ')', '{', '}', '[', ']', '|', ';', '*', '?', '<', '>', '&', '\\'])
			|| s.contains(|c: char| c.is_whitespace() || c.is_control())
			// Let Yazi resolve named homes instead of letting Nushell guess their paths.
			|| s.strip_prefix('~').is_some_and(|tail| !tail.is_empty() && !tail.starts_with(is_separator))
			|| s.split(is_separator).any(|part| part.len() >= 3 && part.trim_matches('.').is_empty())
	}
}

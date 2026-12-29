use std::fmt::{self, Display};

pub(super) struct ConfigKey<'a> {
	section:          &'static str,
	pub(super) name:  &'static str,
	pub(super) value: &'a str,
}

impl Display for ConfigKey<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}={}", self.name, self.value)
	}
}

impl ConfigKey<'static> {
	pub(super) const MIME: Self = Self {
		section: "[Default Applications]",
		name:    "inode/directory",
		value:   "yazi.desktop;",
	};
	pub(super) const PORTAL: Self = Self {
		section: "[preferred]",
		name:    "org.freedesktop.impl.portal.FileChooser",
		value:   "yazi",
	};
}

impl ConfigKey<'_> {
	pub(super) fn get<'a>(&self, text: &'a str) -> Option<&'a str> {
		Self::line(text, self.section, self.name).map(|(_, value)| value)
	}

	pub(super) fn matches(&self, text: &str) -> bool { self.get(text) == Some(self.value) }

	pub(super) fn set(&self, mut text: String) -> String {
		// Replace existing keys in place to avoid duplicates and preserve line endings.
		if let Some((old, _)) = Self::line(&text, self.section, self.name) {
			let old = old.trim_end_matches(['\r', '\n']);
			text.replace_range(text.substr_range(old).unwrap(), &self.to_string());
			return text;
		}

		if !text.is_empty() && !text.ends_with('\n') {
			text.push('\n');
		}

		let line = format!("{self}\n");
		if let Some(header) = text.split_inclusive('\n').find(|l| l.trim() == self.section) {
			text.insert_str(text.substr_range(header).unwrap().end, &line);
		} else {
			text.extend([self.section, "\n", &line]);
		}
		text
	}

	pub(super) fn restore(&self, mut text: String, previous: Option<&str>) -> Option<String> {
		let (old, _) = Self::line(&text, self.section, self.name).filter(|&(_, v)| v == self.value)?;
		let (old, new) = match previous {
			Some(value) => (old.trim_end_matches(['\r', '\n']), ConfigKey { value, ..*self }.to_string()),
			None => (old, String::new()),
		};

		text.replace_range(text.substr_range(old).unwrap(), &new);
		Some(text)
	}

	fn line<'a>(text: &'a str, section: &str, name: &str) -> Option<(&'a str, &'a str)> {
		let mut it = text.split_inclusive('\n');
		it.find(|l| l.trim() == section)?;
		it.take_while(|l| !l.trim_start().starts_with('[')).find_map(|line| {
			let (k, v) = line.split_once('=')?;
			(k.trim() == name).then(|| (line, v.trim()))
		})
	}
}

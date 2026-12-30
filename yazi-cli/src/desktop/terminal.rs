use std::{ffi::OsString, io, ops::Deref, path::PathBuf, process::Command};

use anyhow::{Context, Result, bail};
use strum::VariantNames;
use yazi_config::cli::{Cli, DesktopTerminal};
use yazi_macro::{outln, writef};

pub struct Terminal(DesktopTerminal);

impl Deref for Terminal {
	type Target = DesktopTerminal;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl Terminal {
	pub fn configure() -> Result<()> {
		let terminal = Self::prompt()?;
		let mut cli = Cli::load()?;
		cli.desktop.terminal = *terminal;
		cli.save()
	}

	pub fn configured() -> Result<Self> { Ok(Self(Cli::load()?.desktop.terminal)) }

	pub fn command(&self) -> Result<Command> {
		use DesktopTerminal::*;

		let (program, args): (&str, &[&str]) = match self.0 {
			Unconfigured => bail!("Missing [desktop].terminal in cli.toml"),
			Kitty => ("kitty", &["--"]),
			Foot => ("foot", &["--"]),
			WezTerm => ("wezterm", &["start", "--always-new-process", "--"]),
			GnomeTerminal => ("gnome-terminal", &["--wait", "--"]),
			Konsole => ("konsole", &["--separate", "-e"]),
			Ghostty if cfg!(target_os = "macos") => ("open", &["-na", "Ghostty.app", "--args", "-e"]),
			Ghostty => ("ghostty", &["--gtk-single-instance=false", "-e"]),
			Alacritty => ("alacritty", &["-e"]),
			WindowsTerminal => ("wt.exe", &["--window", "new", "new-tab", "--"]),
		};

		let mut cmd = Command::new(program);
		cmd.args(args).arg("yazi");
		Ok(cmd)
	}

	fn prompt() -> Result<Self> {
		for name in DesktopTerminal::VARIANTS.iter().filter(|name| !name.is_empty()) {
			outln!("{name}")?;
		}
		writef!(io::stdout(), "Preferred terminal: ")?;

		let mut input = String::new();
		io::stdin().read_line(&mut input)?;
		Ok(Self(input.trim().parse().ok().context("Invalid terminal selection")?))
	}

	#[cfg(windows)]
	pub fn escape(&self, path: PathBuf) -> OsString {
		use bstr::ByteSlice;
		use yazi_shim::wtf8::FromWtf8Vec;

		if !self.is_windows_terminal() {
			return path.into_os_string();
		}

		let bytes = path.as_os_str().as_encoded_bytes();
		OsString::from_wtf8_vec(bytes.replace(b";", b"\\;")).unwrap()
	}

	#[cfg(not(windows))]
	pub fn escape(&self, path: PathBuf) -> OsString { path.into_os_string() }
}

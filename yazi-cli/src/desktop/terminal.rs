use std::{ffi::OsString, io, ops::Deref, path::Path, process::Command};

use anyhow::{Context, Result, bail};
use bstr::ByteSlice;
use strum::IntoEnumIterator;
use yazi_config::cli::{Cli, DesktopTerminal};
use yazi_macro::{outln, writef};
use yazi_shim::{strum::IntoStr, wtf8::FromWtf8Vec};

use super::Launcher;

pub struct Terminal(DesktopTerminal);

impl Deref for Terminal {
	type Target = DesktopTerminal;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl Terminal {
	pub fn configure() -> Result<()> {
		let terminal = Self::prompt()?;
		let mut cli = Cli::load()?;
		cli.desktop.terminal = terminal;
		cli.save()
	}

	pub fn configured() -> Result<Self> { Ok(Self(Cli::load()?.desktop.terminal)) }

	pub fn command(&self) -> Result<Command> {
		use DesktopTerminal::*;

		let (program, args): (&str, &[&str]) = match self.0 {
			Unconfigured => bail!("Missing [desktop].terminal in cli.toml"),
			Alacritty => (self.into_str(), &["-e"]),
			Contour => (self.into_str(), &["--"]),
			Foot => (self.into_str(), &["--"]),
			Footclient => (self.into_str(), &["--client-environment", "--"]),
			Ghostty if cfg!(target_os = "macos") => ("open", &["-na", "Ghostty.app", "--args", "-e"]),
			Ghostty => (self.into_str(), &["--gtk-single-instance=false", "-e"]),
			GnomeTerminal => (self.into_str(), &["--wait", "--"]),
			Kitty => (self.into_str(), &["--"]),
			Konsole => (self.into_str(), &["--separate", "-e"]),
			Lxterminal => (self.into_str(), &["--no-remote", "-e"]),
			Rio => (self.into_str(), &["-e"]),
			WezTerm => ("wezterm", &["start", "--always-new-process", "--"]),
			WindowsTerminal => ("wt.exe", &["--window", "new", "new-tab", "--"]),
			Xterm => (self.into_str(), &["-e"]),
		};

		let mut cmd = Command::new(program);
		cmd.args(args).arg("yazi");
		Ok(cmd)
	}

	fn prompt() -> Result<DesktopTerminal> {
		for terminal in DesktopTerminal::iter() {
			outln!("{}", terminal.into_str())?;
		}
		writef!(io::stdout(), "Preferred terminal: ")?;

		let mut input = String::new();
		io::stdin().read_line(&mut input)?;
		input.trim().parse().ok().context("Invalid terminal selection")
	}

	pub(super) fn entry(&self, path: &Path) -> OsString {
		if self.is_windows_terminal() {
			let mut buf = b"regular://".to_vec();
			path.as_os_str().as_encoded_bytes().replace_into(b";", b"\\;", &mut buf);
			return OsString::from_wtf8_vec(buf).unwrap();
		}

		Launcher::entry("regular~://", path).into()
	}
}

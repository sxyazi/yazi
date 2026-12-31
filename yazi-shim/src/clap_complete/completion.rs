use std::{env, ffi::OsString, io::{self, BufWriter, Write}};

use anyhow::ensure;
use clap::{Command, builder::StyledStr};
use clap_complete::{CompletionCandidate, engine};

use super::Shell;
use crate::OptionExt;

pub struct Completion;

impl Completion {
	pub fn complete<F>(
		shell: Shell,
		index: Option<usize>,
		mut words: Vec<OsString>,
		factory: F,
	) -> anyhow::Result<()>
	where
		F: FnOnce() -> Command,
	{
		ensure!(!words.is_empty(), "Missing completion command word");
		let index = index.unwrap_or(words.len() - 1);
		if index == words.len() {
			words.push(OsString::new());
		}
		ensure!(index < words.len(), "Completion index is out of bounds");

		let mut output = BufWriter::new(io::stdout().lock());
		for c in engine::complete(&mut factory(), words, index, env::current_dir().ok().as_deref())? {
			Self::write(&mut output, shell, c)?;
		}

		output.flush()?;
		Ok(())
	}

	fn write(
		output: &mut impl Write,
		shell: Shell,
		candidate: CompletionCandidate,
	) -> io::Result<()> {
		let Some(value) = candidate.get_value().to_str() else { return Ok(()) };
		if value.contains('\0') {
			return Ok(());
		} else if shell == Shell::Bash {
			return write!(output, "{value}\0");
		} else if shell.rejects_control_chars(value) {
			return Ok(());
		}

		write!(output, "{}", shell.format_value(value))?;

		if let Some(help) = candidate.get_help().and_then(Self::format_help) {
			if shell == Shell::Zsh {
				write!(output, ":{}", help.replace('\\', "\\\\"))?;
			} else if matches!(shell, Shell::Fish | Shell::Nu | Shell::PowerShell) {
				write!(output, "\t{help}")?;
			}
		}

		writeln!(output)
	}

	fn format_help(help: &StyledStr) -> Option<String> {
		let help = help.to_string();
		let line = help.lines().next().non_empty()?;
		Some(line.replace(char::is_control, " "))
	}
}

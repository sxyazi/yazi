use std::path::PathBuf;

#[derive(clap::Subcommand, strum::EnumIs)]
pub enum CommandDesktop {
	/// Set Yazi as the desktop file manager.
	Enable,
	/// Restore the previous file manager.
	Disable,
	/// Show the current default file manager integration.
	Status,
	#[command(hide = true)]
	Open {
		#[arg(default_value = ".")]
		path: PathBuf,
		#[arg(long)]
		here: bool,
	},
	#[cfg(target_os = "linux")]
	#[command(hide = true)]
	Serve {
		#[arg(long)]
		portal: bool,
	},
}

use std::process;

use anyhow::Result;
use tokio::{fs, join, task};
use yazi_boot::{BOOT, Output};
use yazi_core::Ctx;
use yazi_emulator::EMULATOR;
use yazi_fs::file::File;
use yazi_macro::succ;
use yazi_parser::app::QuitForm;
use yazi_shared::{data::Data, strand::{AsStrandJoin, StrandLike, ToStrandJoin}};
use yazi_tui::Raterm;

use crate::Actor;

pub struct Quit;

impl Actor for Quit {
	type Form = QuitForm;

	const NAME: &str = "quit";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		cx.tasks.shutdown();
		cx.mgr.shutdown();
		yazi_plugin::shutdown();

		let cwd = opt.should_write_cwd().then(|| cx.current().file.clone());
		task::spawn_local(async move {
			_ = join!(
				yazi_dds::shutdown(),
				yazi_dds::STATE.drain(),
				Self::write(&BOOT.cwd_file, cwd.as_slice()),
				Self::write(&BOOT.chooser_file, &opt.selected),
				EMULATOR.probe.wait(),
			);

			Raterm::stop();
			process::exit(opt.code);
		});

		succ!();
	}
}

impl Quit {
	async fn write(outputs: &[Output], files: &[File]) {
		if files.is_empty() {
			return;
		}

		for output in outputs {
			let sep = output.separator();
			let data = if output.is_url() {
				files.join(sep)
			} else {
				files.iter().map(File::content_path).join(sep)
			};

			fs::write(output.path(), data.encoded_bytes()).await.ok();
		}
	}
}

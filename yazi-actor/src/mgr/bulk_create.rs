use std::{fmt::{self, Display}, io::{self, Read, Write}, mem::DropGuard, path::{MAIN_SEPARATOR, Path}};

use anyhow::Result;
use tokio::fs;
use yazi_config::{YAZI, opener::OpenerRuleArc};
use yazi_core::Ctx;
use yazi_dds::Pubsub;
use yazi_fs::{engine::RwFile, files::Files, op::FilesOp, splatter::Splatter};
use yazi_macro::{log_if_err, succ, writef};
use yazi_parser::VoidForm;
use yazi_proxy::TasksProxy;
use yazi_scheduler::{AppProxy, NotifyProxy, process::ShellOpt};
use yazi_shared::{data::Data, strand::Strand, url::{UrlBuf, UrlLike}};
use yazi_shim::{path::CROSS_SEPARATOR, vec::VecExt};
use yazi_tty::{TTY, sequence::EraseDisplay};
use yazi_vfs::engine;
use yazi_watcher::WATCHER;

use crate::Actor;
pub struct BulkCreate;
impl Actor for BulkCreate {
	type Form = VoidForm;

	const NAME: &str = "bulk_create";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		let Some(opener) = Self::opener() else {
			succ!(NotifyProxy::push_warn("Bulk create", "No text opener found"));
		};

		let cwd = cx.cwd().to_owned();
		tokio::spawn(async move {
			let tmp = YAZI.preview.tmpfile("bulk-create");
			let file = RwFile::create_new(&tmp).await?;

			let tmp = DropGuard::new(tmp, |tmp| _ = tokio::spawn(fs::remove_file(tmp)));

			TasksProxy::process_exec(ShellOpt {
				cwd:    cwd.clone(),
				cmd:    Splatter::new(&[file.into_file().await?]).splat(&opener.run)?,
				block:  opener.block,
				orphan: opener.orphan,
			})
			.await;

			let _permit = AppProxy::suspend().await;

			let content = fs::read_to_string(&*tmp).await?;
			Self::r#do(cwd, content.lines().filter_map(Entry::parse).collect()).await
		});
		succ!()
	}
}

impl BulkCreate {
	async fn r#do(cwd: UrlBuf, todo: Vec<Entry<'_>>) -> Result<()> {
		let Some(todo) = todo.non_empty() else { return Ok(()) };
		writef!(TTY.writer(), "{}\n", EraseDisplay::All)?;

		if !Self::ask_continue(&todo)? {
			return Ok(()); // TODO: support `bulk_exit`?
		}

		let permit = WATCHER.acquire().await.unwrap();
		let (mut failed, mut succeeded) = (vec![], Files::with_capacity(todo.len()));
		for entry in todo {
			let Ok(dst) = cwd.try_join(entry.path) else {
				failed.push(format!("{entry}: Invalid path"));
				continue;
			};

			let result = if entry.is_dir {
				engine::create_dir_all(&dst).await
			} else if let Some(parent) = dst.parent() {
				engine::create_dir_all(parent).await.ok();
				engine::create_file_new(&dst).await.map(drop)
			} else {
				Err(io::Error::other("No parent directory"))
			};

			if let Err(e) = result {
				failed.push(format!("{entry}: {e}"));
			} else if let Ok(f) = engine::file(dst).await {
				succeeded.push(f);
			} else {
				failed.push(format!("{entry}: Failed to retrieve file info"));
			}
		}

		if !succeeded.is_empty() {
			log_if_err!(Pubsub::pub_after_bulk_create(succeeded.urls()));
			FilesOp::create(succeeded);
		}
		drop(permit);

		if !failed.is_empty() {
			Self::output_failed(failed)?;
		}
		Ok(())
	}

	fn opener() -> Option<OpenerRuleArc> {
		YAZI
			.open
			.match_dummy(Path::new("bulk-create.txt"), "text/plain")
			.and_then(|r| YAZI.opener.block(&r))
	}

	fn ask_continue(todo: &[Entry]) -> Result<bool> {
		{
			let mut w = TTY.lockout();
			for entry in todo {
				writeln!(w, "{entry}")?;
			}
			writef!(w, "Continue to create? (y/N): ")?;
		}

		let mut buf = [0; 10];
		_ = TTY.reader().read(&mut buf)?;
		Ok(buf[0] == b'y' || buf[0] == b'Y')
	}

	fn output_failed(failed: Vec<String>) -> io::Result<()> {
		let mut stdout = TTY.lockout();
		writeln!(stdout, "{}\nFailed to create:", EraseDisplay::All)?;

		for err in failed {
			writeln!(stdout, "{err}")?;
		}

		writef!(stdout, "\nPress ENTER to exit\n")?;
		TTY.reader().read_exact(&mut [0])
	}
}

// --- Entry
struct Entry<'a> {
	path:   Strand<'a>,
	is_dir: bool,
}

impl<'a> Entry<'a> {
	fn parse(s: &'a str) -> Option<Self> {
		let (path, is_dir) = match s.strip_suffix(CROSS_SEPARATOR) {
			Some(p) => (p, true),
			None => (s, false),
		};

		Some(Self { path: Strand::from(path).non_empty()?, is_dir })
	}
}

impl Display for Entry<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		if self.is_dir {
			write!(f, "{}{MAIN_SEPARATOR}", self.path.display())
		} else {
			self.path.display().fmt(f)
		}
	}
}

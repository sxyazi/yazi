use std::{io::{self, Read, Write}, mem::DropGuard, path::Path};

use anyhow::Result;
use futures::TryFutureExt;
use hashbrown::HashMap;
use tokio::{fs, io::AsyncWriteExt};
use yazi_config::{YAZI, opener::OpenerRuleArc};
use yazi_core::Ctx;
use yazi_dds::Pubsub;
use yazi_fs::{RenamePair, RenamePlan, engine::RwFile, file::File, max_common_root, op::FilesOp, path::skip_url, splatter::Splatter};
use yazi_macro::{log_if_err, succ, writef};
use yazi_parser::VoidForm;
use yazi_proxy::TasksProxy;
use yazi_scheduler::{AppProxy, NotifyProxy, process::ShellOpt};
use yazi_shared::{data::Data, strand::{AsStrandJoin, StrandLike}, url::UrlBuf};
use yazi_shim::IteratorExt;
use yazi_tty::{TTY, sequence::EraseDisplay};
use yazi_vfs::{engine, maybe_exists};
use yazi_watcher::WATCHER;

use crate::Actor;

pub struct BulkRename;

impl Actor for BulkRename {
	type Form = VoidForm;

	const NAME: &str = "bulk_rename";

	fn act(cx: &mut Ctx, _: Self::Form) -> Result<Data> {
		let Some(opener) = Self::opener() else {
			succ!(NotifyProxy::push_warn("Bulk rename", "No text opener found"));
		};

		let selected: Vec<_> = cx.tab().selected_or_hovered_urls().owned().collect();
		if selected.is_empty() {
			succ!(NotifyProxy::push_warn("Bulk rename", "No files selected"));
		}

		let cwd = cx.cwd().to_owned();
		let root = max_common_root(&selected);
		let batcher = cx.core.mgr.batcher.clone();
		tokio::spawn(async move {
			let tmp = YAZI.preview.tmpfile("bulk-rename");
			let old: Vec<_> = selected.iter().map(|u| skip_url(u, root)).collect();

			let mut rw = RwFile::create_new(&tmp).await?;
			let tmp = DropGuard::new(tmp, |tmp| _ = tokio::spawn(fs::remove_file(tmp)));

			rw.write_all(old.iter().join("\n".into()).encoded_bytes()).await?;
			rw.flush().await?;
			let pending = batcher.prime(&tmp);

			TasksProxy::process_exec(ShellOpt {
				cwd,
				cmd: Splatter::new(&[rw.into_file().await?]).splat(&opener.run)?,
				block: opener.block,
				orphan: opener.orphan,
			})
			.await;
			let _permit = AppProxy::suspend().await;

			let content = fs::read_to_string(&*tmp).await?;
			let pairs: Vec<_> = old.iter().zip(content.lines()).map(RenamePair::from).collect();
			let decision = pending.finish();
			Self::r#do(root, &selected, &pairs, decision).await
		});
		succ!();
	}
}

impl BulkRename {
	async fn r#do(
		root: usize,
		selected: &[UrlBuf],
		pairs: &[RenamePair<'_>],
		decision: Option<bool>,
	) -> Result<()> {
		writef!(TTY.writer(), "{}\n", EraseDisplay::All)?;
		if selected.len() != pairs.len() {
			#[rustfmt::skip]
			writef!(TTY.writer(), "Number of new and old file names mismatch (New: {}, Old: {}).\nPress <Enter> to exit...", pairs.len(), selected.len())?;

			TTY.reader().read_exact(&mut [0])?;
			return Ok(());
		}

		let plan = RenamePlan::new(pairs);
		if plan.order.is_empty() || !Self::ask_continue(&plan, decision)? {
			return Ok(());
		}

		let permit = WATCHER.acquire().await.unwrap();
		let (mut succeeded, mut failed) = Self::rename_linear(root, selected, &plan).await;
		let (cycle_succeeded, cycle_failed) = Self::rename_cycles(selected, &plan).await;
		succeeded.extend(cycle_succeeded);
		failed.extend(cycle_failed);

		if !succeeded.is_empty() {
			log_if_err!(Pubsub::pub_after_bulk_rename(succeeded.iter()));
			FilesOp::rename(succeeded);
		}

		drop(permit);
		if !failed.is_empty() {
			Self::output_failed(failed)?;
		}

		Ok(())
	}

	async fn rename_linear(
		root: usize,
		selected: &[UrlBuf],
		plan: &RenamePlan<'_>,
	) -> (HashMap<UrlBuf, File>, Vec<String>) {
		let (mut succeeded, mut failed) = (HashMap::with_capacity(plan.linear().len()), Vec::new());

		for &i in plan.linear() {
			let pair = &plan.pairs[i];

			let old = &selected[i];
			let Ok(new) = pair.target_url(old, root) else {
				failed.push(format!("{pair}: Invalid new file name"));
				continue;
			};

			if maybe_exists(&new).await && !engine::same_entry(old, &new).await.is_ok_and(|s| s.is_same())
			{
				failed.push(format!("{pair}: Destination already exists"));
				continue;
			}

			match engine::rename(old, new).and_then(engine::file).await {
				Ok(file) => _ = succeeded.insert(old.clone(), file),
				Err(e) => failed.push(format!("{pair}: {e}")),
			}
		}

		(succeeded, failed)
	}

	async fn rename_cycles(
		selected: &[UrlBuf],
		plan: &RenamePlan<'_>,
	) -> (Vec<(UrlBuf, File)>, Vec<String>) {
		let (mut succeeded, mut failed) = (Vec::new(), Vec::new());

		for cycle in plan.cycles() {
			let olds = cycle.iter().map(|&i| &selected[i]); // e.g. `a, b, c`
			let news = olds.clone().cycle().skip(1); // e.g. `b, c, a, …`

			if let Err(e) = yazi_vfs::rotate(olds).await {
				failed.extend(cycle.iter().map(|&i| format!("{}: {e}", plan.pairs[i])));
				continue;
			}

			for (&i, new) in cycle.iter().zip(news) {
				match engine::file(new).await {
					Ok(file) => succeeded.push((selected[i].clone(), file)),
					Err(e) => failed.push(format!("{}: {e}", plan.pairs[i])),
				}
			}
		}

		(succeeded, failed)
	}

	fn opener() -> Option<OpenerRuleArc> {
		YAZI
			.open
			.match_dummy(Path::new("bulk-rename.txt"), "text/plain")
			.and_then(|r| YAZI.opener.block(&r))
	}

	fn ask_continue(plan: &RenamePlan<'_>, decision: Option<bool>) -> io::Result<bool> {
		if let Some(decision) = decision {
			return Ok(decision);
		}

		{
			let mut w = TTY.lockout();
			for pair in plan.iter() {
				writeln!(w, "{pair}")?;
			}
			writef!(w, "Continue to rename? (y/N): ")?;
		}

		let mut buf = [0; 10];
		_ = TTY.reader().read(&mut buf)?;
		Ok(matches!(buf[0], b'y' | b'Y'))
	}

	fn output_failed(failed: Vec<String>) -> io::Result<()> {
		let mut stdout = TTY.lockout();
		writeln!(stdout, "{}\nFailed to rename:", EraseDisplay::All)?;

		for err in failed {
			writeln!(stdout, "{err}")?;
		}

		writef!(stdout, "\nPress ENTER to exit\n")?;
		TTY.reader().read_exact(&mut [0])
	}
}

use anyhow::Result;
use yazi_macro::{render, succ};
use yazi_shared::{data::Data, replace_cow};

use crate::input::{Input, InputMode, op::InputOp};

impl Input {
	pub(crate) fn replace(&mut self, _: ()) -> Result<Data> {
		let snap = self.snap_mut();
		if snap.mode == InputMode::Normal {
			snap.op = InputOp::None;
			snap.mode = InputMode::Replace;
			render!();
		}
		succ!();
	}

	pub(crate) fn insert_str(&mut self, s: &str) -> Result<Data> {
		let s = replace_cow(replace_cow(s, "\r", " "), "\n", " ");

		let snap = self.snap_mut();
		if snap.cursor < 1 {
			snap.value.insert_str(0, &s);
		} else {
			snap.value.insert_str(snap.idx(snap.cursor).unwrap(), &s);
		}

		act!(r#move, self, s.chars().count() as isize)?;
		self.flush_all();
		succ!(render!());
	}

	pub(crate) fn replace_str(&mut self, s: &str) -> Result<Data> {
		let s = replace_cow(replace_cow(s, "\r", " "), "\n", " ");

		let snap = self.snap_mut();
		snap.mode = InputMode::Normal;

		let start = snap.idx(snap.cursor).unwrap();
		if let Some(c) = snap.value[start..].chars().next() {
			snap.value.replace_range(start..start + c.len_utf8(), &s);
		}

		self.snaps.tag(self.width()).then(|| self.flush_all());
		succ!(render!());
	}
}

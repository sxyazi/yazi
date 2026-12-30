use std::ops::Range;

use anyhow::Result;
use yazi_macro::{render, succ};
use yazi_shared::data::Data;

use crate::input::{Input, op::InputOp, parser::CasefyOpt};

impl Input {
	pub(crate) fn casefy(&mut self, opt: CasefyOpt) -> Result<Data> {
		let snap = self.snap_mut();
		if !matches!(snap.op, InputOp::Select(_)) {
			succ!();
		}

		let range = snap.op.range(snap.cursor, true).unwrap();
		let Range { start, end } = snap.idx(range.start)..snap.idx(range.end);

		let (start, end) = (start.unwrap(), end.unwrap());
		opt.transform(&mut snap.value[start..end]);

		snap.op = InputOp::None;
		snap.cursor = range.start;
		self.snaps.tag(self.width()).then(|| self.flush_all());

		act!(r#move, self)?;
		succ!(render!());
	}
}

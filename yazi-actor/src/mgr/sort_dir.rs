use anyhow::Result;
use yazi_core::Ctx;
use yazi_macro::succ;
use yazi_parser::{mgr::SortDirForm, spark::SparkKind};
use yazi_shared::{Source, data::Data};

use crate::Actor;

pub struct SortDir;

impl Actor for SortDir {
	type Form = SortDirForm;

	const NAME: &str = "sort_dir";

	fn act(cx: &mut Ctx, form: Self::Form) -> Result<Data> {
		if let Some(folder) = cx.tab_mut().folder_mut(&form.url)
			&& let Some(sorter) = form.opts.propose(*folder.entries.sorter())
		{
			folder.entries.set_sorter(sorter);
		}
		succ!()
	}

	fn hook(cx: &Ctx, _: &Self::Form) -> Option<SparkKind> {
		(cx.source() == Source::Ind).then_some(SparkKind::IndSortDir)
	}
}

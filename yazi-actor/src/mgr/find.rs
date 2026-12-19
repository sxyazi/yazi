use std::{pin::pin, time::Duration};

use anyhow::Result;
use tokio_stream::{StreamExt, wrappers::UnboundedReceiverStream};
use yazi_config::YAZI;
use yazi_core::{Ctx, mgr::FindOpt};
use yazi_macro::succ;
use yazi_parser::mgr::FindForm;
use yazi_proxy::MgrProxy;
use yazi_shared::{Debounce, data::Data};
use yazi_widgets::input::InputEvent;

use crate::{Actor, act, input};

pub struct Find;

impl Actor for Find {
	type Form = FindForm;

	const NAME: &str = "find";

	fn act(cx: &mut Ctx, Self::Form { opt }: Self::Form) -> Result<Data> {
		if !opt.query.is_empty() && !opt.interactive {
			return act!(mgr:find_do, cx, opt);
		}

		let input = input!(cx, YAZI.input.find(opt.previous).with_value(opt.query))?;
		tokio::spawn(async move {
			let mut rx =
				pin!(Debounce::new(UnboundedReceiverStream::new(input), Duration::from_millis(50)));

			while let Some(InputEvent::Submit(s) | InputEvent::Type(s)) = rx.next().await {
				MgrProxy::find_do(FindOpt { query: s.into(), ..opt });
			}
		});

		succ!()
	}
}

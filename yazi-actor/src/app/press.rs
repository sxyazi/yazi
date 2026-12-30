use anyhow::Result;
use yazi_config::{KEYMAP, keymap::Key};
use yazi_core::{Ctx, which::WhichOpt};
use yazi_macro::succ;
use yazi_parser::{app::PressForm, spark::SparkKind};
use yazi_shared::{Layer, data::Data};
use yazi_term::event::KeyEvent;

use crate::{Actor, act};

pub struct Press;

impl Actor for Press {
	type Form = PressForm;

	const NAME: &str = "press";

	fn act(cx: &mut Ctx, PressForm { key }: Self::Form) -> Result<Data> {
		use Layer::*;

		if Self::r#type(cx, &key)? {
			succ!();
		}

		let Ok(key) = Key::try_from(key) else { succ!() };
		let layer = cx.layer();
		let result = match layer {
			Null | App | Notify => unreachable!(),
			Mgr | Tasks | Spot | Pick | Input | Confirm => Self::matches(cx, key, layer, layer),
			Help => Self::matches(cx, key, Help, Help).or_else(|| Self::matches(cx, key, Input, Help)),
			Cmp => Self::matches(cx, key, Cmp, Cmp).or_else(|| Self::matches(cx, key, Input, Input)),
			Which => {
				cx.which.r#type(key);
				succ!();
			}
		};

		Ok(result.unwrap_or_default())
	}

	fn hook(_: &Ctx, _: &Self::Form) -> Option<SparkKind> { Some(SparkKind::KeyAppPress) }
}

impl Press {
	fn r#type(cx: &mut Ctx, key: &KeyEvent) -> Result<bool> {
		match cx.layer() {
			Layer::Help => cx.help.r#type(key),
			Layer::Input | Layer::Cmp => cx.input.r#type(key),
			_ => Ok(false),
		}
	}

	fn matches(cx: &mut Ctx, key: Key, src: Layer, dst: Layer) -> Option<Data> {
		let chords = KEYMAP.chords(src);
		let chord = chords.iter().find(|c| c.on.first() == Some(&key))?;

		Some(if chord.on.len() > 1 {
			act!(which:activate, cx, WhichOpt::new(src, dst, key)).ok();
			Data::Nil
		} else {
			Data::Any(Box::new(chord.to_seq(dst)))
		})
	}
}

use std::{mem, str::FromStr};

use anyhow::{Result, bail};
use hashbrown::HashMap;
use mlua::{UserData, UserDataFields};
use serde_with::DeserializeFromStr;
use yazi_shim::{CompactString, OptionExt, mlua::CacheableFields};

use crate::{data::{Data, DataKey}, sendable::Sendable};

#[derive(Clone, Debug, Default, DeserializeFromStr)]
pub struct Cmd {
	pub name: CompactString,
	pub args: HashMap<DataKey, Data>,
}

impl FromStr for Cmd {
	type Err = anyhow::Error;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		let (words, last) = crate::shell::unix::split(s, true)?;
		let mut it = words.into_iter();

		let Some(name) = it.next().non_empty() else {
			bail!("command name cannot be empty");
		};

		Ok(Self { name: name.into(), args: Self::parse_args(it, last) })
	}
}

impl Cmd {
	pub(crate) fn null() -> Self { Self { name: "null".into(), ..Default::default() } }

	pub fn parse_args<I>(words: I, last: Option<String>) -> HashMap<DataKey, Data>
	where
		I: IntoIterator<Item = String>,
	{
		let mut i = 0usize;
		words
			.into_iter()
			.map(|s| (s, true))
			.chain(last.map(|s| (s, false)))
			.map(|(word, normal)| {
				let Some(arg) = word.strip_prefix("--").filter(|s| normal && !s.is_empty()) else {
					i += 1;
					return ((i - 1).into(), word.into());
				};

				let (key, val) =
					arg.split_once('=').map_or((arg, Data::Boolean(true)), |(k, v)| (k, v.into()));

				(key.to_owned().into(), val)
			})
			.collect()
	}
}

impl UserData for Cmd {
	fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
		let mut fields = CacheableFields::new(fields);

		fields.add_cached_field_mut("name", |_, me| Ok(mem::take(&mut me.name)));

		fields.add_cached_field_mut("args", |lua, me| {
			Sendable::args_to_table(lua, mem::take(&mut me.args))
		});
	}
}

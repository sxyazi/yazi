use std::{fmt::{self, Display}, ops::{Deref, DerefMut}, str::FromStr};

use anyhow::{Result, bail};
use mlua::{FromLua, Lua, UserData, UserDataFields, Value};
use serde_with::DeserializeFromStr;
use yazi_shim::{CompactString, mlua::UserDataFieldsExt};

use crate::{Layer, Source, data::{Data, DataAny, DataKey}, event::{Cmd, Replier}, scope::Scope};

#[derive(Clone, Debug, Default, DeserializeFromStr)]
pub struct Action {
	pub(crate) cmd: Cmd,
	pub layer:      Layer,
	pub source:     Source,
	pub scope:      Scope,
}

impl Deref for Action {
	type Target = Cmd;

	fn deref(&self) -> &Self::Target { &self.cmd }
}

impl DerefMut for Action {
	fn deref_mut(&mut self) -> &mut Self::Target { &mut self.cmd }
}

impl Action {
	pub fn new(name: impl Into<CompactString>, source: Source, mut layer: Layer) -> Result<Self> {
		let mut name = name.into();

		if let Some(i) = name.find(':') {
			layer = name[..i].parse()?;
			name.drain(..=i);
		}

		Ok(Self { cmd: Cmd { name, args: Default::default() }, layer, source, ..Self::default() })
	}

	pub fn new_relay(name: impl Into<CompactString>) -> Self {
		Self::new(name, Source::Relay, Layer::Null).unwrap_or(Self::null())
	}

	pub fn new_relay_args<N, D, I>(name: N, args: I) -> Self
	where
		N: Into<CompactString>,
		D: Into<Data>,
		I: IntoIterator<Item = D>,
	{
		let mut action = Self::new(name, Source::Relay, Layer::Null).unwrap_or(Self::null());
		action.args =
			args.into_iter().enumerate().map(|(i, a)| (DataKey::Integer(i as i64), a.into())).collect();
		action
	}

	fn null() -> Self { Self { cmd: Cmd::null(), ..Self::default() } }

	fn len(&self) -> usize { self.args.len() }

	// --- With
	pub fn with(mut self, name: impl Into<DataKey>, value: impl Into<Data>) -> Self {
		self.args.insert(name.into(), value.into());
		self
	}

	pub fn with_list<I>(mut self, name: impl Into<DataKey>, values: I) -> Self
	where
		I: IntoIterator,
		I::Item: Into<Data>,
	{
		self.args.insert(name.into(), values.into_iter().map(Into::into).collect());
		self
	}

	pub fn with_any(mut self, name: impl Into<DataKey>, data: impl DataAny) -> Self {
		self.args.insert(name.into(), Data::Any(Box::new(data)));
		self
	}

	pub fn with_opt(mut self, name: impl Into<DataKey>, value: Option<impl Into<Data>>) -> Self {
		if let Some(value) = value {
			self.args.insert(name.into(), value.into());
		}
		self
	}

	pub fn with_seq<I>(mut self, values: I) -> Self
	where
		I: IntoIterator,
		I::Item: Into<Data>,
	{
		for (i, v) in values.into_iter().enumerate() {
			self.args.insert(DataKey::Integer(i as i64), v.into());
		}
		self
	}

	pub fn with_replier(mut self, tx: impl Into<Replier>) -> Self {
		self.args.insert("replier".into(), Data::Any(Box::new(tx.into())));
		self
	}

	pub fn with_scope(mut self, scope: impl Into<Scope>) -> Self {
		self.scope = scope.into();
		self
	}

	// --- Get
	pub fn get<'a, T>(&'a self, name: impl Into<DataKey>) -> Result<T>
	where
		T: TryFrom<&'a Data>,
		T::Error: Into<anyhow::Error>,
	{
		let name = name.into();
		match self.args.get(&name) {
			Some(data) => data.try_into().map_err(Into::into),
			None => bail!("argument not found: {:?}", name),
		}
	}

	pub fn str(&self, name: impl Into<DataKey>) -> &str { self.get(name).unwrap_or_default() }

	pub fn bool(&self, name: impl Into<DataKey>) -> bool { self.get(name).unwrap_or(false) }

	pub fn opt<'a, T>(&'a self, name: impl Into<DataKey>) -> Result<Option<T>>
	where
		T: TryFrom<&'a Data>,
		T::Error: Into<anyhow::Error>,
	{
		self.args.get(&name.into()).map(T::try_from).transpose().map_err(Into::into)
	}

	fn any<T: 'static>(&self, name: impl Into<DataKey>) -> Option<&T> {
		self.args.get(&name.into())?.as_any()
	}

	pub fn replier(&self) -> Option<&Replier> { self.any("replier") }

	pub fn first<'a, T>(&'a self) -> Result<T>
	where
		T: TryFrom<&'a Data>,
		T::Error: Into<anyhow::Error>,
	{
		self.get(0)
	}

	pub fn second<'a, T>(&'a self) -> Result<T>
	where
		T: TryFrom<&'a Data>,
		T::Error: Into<anyhow::Error>,
	{
		self.get(1)
	}

	pub(crate) fn seq<'a, T>(&'a self) -> impl Iterator<Item = T>
	where
		T: TryFrom<&'a Data>,
	{
		(0..self.len()).map_while(|i| self.get::<&Data>(i).ok()?.try_into().ok())
	}

	// --- Take
	pub(crate) fn take<T>(&mut self, name: impl Into<DataKey>) -> Result<T>
	where
		T: TryFrom<Data>,
		T::Error: Into<anyhow::Error>,
	{
		let name = name.into();
		match self.args.remove(&name) {
			Some(data) => data.try_into().map_err(Into::into),
			None => bail!("argument not found: {:?}", name),
		}
	}

	pub(crate) fn take_first<T>(&mut self) -> Result<T>
	where
		T: TryFrom<Data>,
		T::Error: Into<anyhow::Error>,
	{
		self.take(0)
	}

	pub(crate) fn take_second<T>(&mut self) -> Result<T>
	where
		T: TryFrom<Data>,
		T::Error: Into<anyhow::Error>,
	{
		self.take(1)
	}

	pub(crate) fn take_seq<T>(&mut self) -> impl Iterator<Item = T>
	where
		T: TryFrom<Data>,
	{
		(0..self.len()).map_while(|i| self.take::<Data>(i).ok()?.try_into().ok())
	}

	pub(crate) fn take_any<T: 'static>(&mut self, name: impl Into<DataKey>) -> Option<T> {
		self.args.remove(&name.into())?.into_any()
	}

	pub(crate) fn take_any2<T: 'static>(&mut self, name: impl Into<DataKey>) -> Option<Result<T>> {
		self.args.remove(&name.into()).map(Data::into_any2)
	}

	pub(crate) fn take_any_iter<T: 'static>(&mut self) -> impl Iterator<Item = T> {
		(0..self.len()).filter_map(|i| self.args.remove(&DataKey::from(i))?.into_any())
	}

	pub(crate) fn take_replier(&mut self) -> Option<Replier> {
		let replier: Replier = self.take_any("replier")?;
		replier.claim();
		Some(replier)
	}
}

impl Display for Action {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.name)?;

		for i in 0..self.args.len() {
			let Ok(s) = self.get::<&str>(i) else { break };
			write!(f, " {s}")?;
		}

		for (k, v) in &self.args {
			if let DataKey::String(k) = k {
				if v.try_into().is_ok_and(|b| b) {
					write!(f, " --{k}")?;
				} else if let Some(s) = v.as_str() {
					write!(f, " --{k}={s}")?;
				}
			}
		}

		if let Some(id) = self.scope.tab.nz() {
			write!(f, " --scope={id}")?;
		}

		Ok(())
	}
}

impl FromStr for Action {
	type Err = anyhow::Error;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		let cmd = Cmd::from_str(s)?;

		let mut me = Self::new(cmd.name, Source::Unknown, Layer::Null)?;
		me.args = cmd.args;

		if let Some(scope) = me.args.remove(&DataKey::from("scope")) {
			me.scope = scope.try_into()?;
		}

		Ok(me)
	}
}

impl FromLua for Action {
	fn from_lua(value: Value, _: &Lua) -> mlua::Result<Self> {
		Ok(match value {
			Value::String(s) => s.to_str()?.parse()?,
			Value::UserData(ud) => ud.take()?,
			_ => Err(mlua::Error::FromLuaConversionError {
				from:    value.type_name(),
				to:      "Action".to_owned(),
				message: Some("expected a string or an Action".to_string()),
			})?,
		})
	}
}

impl UserData for Action {
	fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
		fields.add_cached_field("cmd", |_, me| Ok(me.cmd.clone()));
	}
}

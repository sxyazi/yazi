use std::ops::Deref;

use anyhow::Result;
use serde::de::DeserializeOwned;

use super::{Action, FromAction};
use crate::{data::{Data, DataKey}, event::Replier};

#[derive(Clone, Debug)]
pub enum ActionCow {
	Owned(Action),
	Borrowed(&'static Action),
}

impl Deref for ActionCow {
	type Target = Action;

	fn deref(&self) -> &Self::Target {
		match self {
			Self::Owned(c) => c,
			Self::Borrowed(c) => c,
		}
	}
}

impl<C> FromAction<C> for () {
	fn from_action(_: ActionCow, _: &C) -> anyhow::Result<Self> { Ok(()) }
}

impl From<Action> for ActionCow {
	fn from(a: Action) -> Self { Self::Owned(a) }
}

impl From<&'static Action> for ActionCow {
	fn from(a: &'static Action) -> Self { Self::Borrowed(a) }
}

impl ActionCow {
	pub fn deserialize<T>(self) -> Result<T, serde::de::value::Error>
	where
		T: DeserializeOwned,
	{
		match self {
			Self::Owned(c) => T::deserialize(c),
			Self::Borrowed(c) => T::deserialize(c),
		}
	}

	pub fn take<'a, T>(&mut self, name: impl Into<DataKey>) -> Result<T>
	where
		T: TryFrom<Data> + TryFrom<&'a Data>,
		<T as TryFrom<Data>>::Error: Into<anyhow::Error>,
		<T as TryFrom<&'a Data>>::Error: Into<anyhow::Error>,
	{
		match self {
			Self::Owned(c) => c.take(name),
			Self::Borrowed(c) => c.get(name),
		}
	}

	pub fn take_first<'a, T>(&mut self) -> Result<T>
	where
		T: TryFrom<Data> + TryFrom<&'a Data>,
		<T as TryFrom<Data>>::Error: Into<anyhow::Error>,
		<T as TryFrom<&'a Data>>::Error: Into<anyhow::Error>,
	{
		match self {
			Self::Owned(c) => c.take_first(),
			Self::Borrowed(c) => c.first(),
		}
	}

	pub fn take_second<'a, T>(&mut self) -> Result<T>
	where
		T: TryFrom<Data> + TryFrom<&'a Data>,
		<T as TryFrom<Data>>::Error: Into<anyhow::Error>,
		<T as TryFrom<&'a Data>>::Error: Into<anyhow::Error>,
	{
		match self {
			Self::Owned(c) => c.take_second(),
			Self::Borrowed(c) => c.second(),
		}
	}

	pub fn take_seq<'a, I, T>(&mut self) -> I
	where
		I: FromIterator<T>,
		T: TryFrom<Data> + TryFrom<&'a Data>,
		<T as TryFrom<Data>>::Error: Into<anyhow::Error>,
		<T as TryFrom<&'a Data>>::Error: Into<anyhow::Error>,
	{
		match self {
			Self::Owned(c) => c.take_seq().collect(),
			Self::Borrowed(c) => c.seq().collect(),
		}
	}

	pub fn take_any<T: 'static>(&mut self, name: impl Into<DataKey>) -> Option<T> {
		match self {
			Self::Owned(c) => c.take_any(name),
			Self::Borrowed(_) => None,
		}
	}

	pub fn take_any2<T: 'static>(&mut self, name: impl Into<DataKey>) -> Option<Result<T>> {
		match self {
			Self::Owned(c) => c.take_any2(name),
			Self::Borrowed(_) => None,
		}
	}

	pub fn take_any_iter<T: 'static>(&mut self) -> impl Iterator<Item = T> {
		match self {
			Self::Owned(c) => Some(c.take_any_iter()),
			Self::Borrowed(_) => None,
		}
		.into_iter()
		.flatten()
	}

	pub fn take_replier(&mut self) -> Option<Replier> {
		match self {
			Self::Owned(c) => c.take_replier(),
			Self::Borrowed(_) => None,
		}
	}
}

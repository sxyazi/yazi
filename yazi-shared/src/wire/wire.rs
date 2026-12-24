use std::{collections::BTreeMap, fmt};

use anyhow::Result;
use ordered_float::OrderedFloat;

use super::{Decoder, Encoder, WireKey};
use crate::{id::Id, url::UrlBuf};

#[derive(Clone, Debug, Default, Eq, Hash, PartialEq)]
pub enum Wire {
	#[default]
	Nil,
	Boolean(bool),
	Integer(i64),
	Number(OrderedFloat<f64>),
	String(String),
	List(Vec<Self>),
	Dict(BTreeMap<WireKey<'static>, Self>),
	Id(Id),
	Url(UrlBuf),
	Bytes(Vec<u8>),
}

impl From<()> for Wire {
	fn from(_: ()) -> Self { Self::Nil }
}

impl From<bool> for Wire {
	fn from(value: bool) -> Self { Self::Boolean(value) }
}

impl From<i64> for Wire {
	fn from(value: i64) -> Self { Self::Integer(value) }
}

impl From<f64> for Wire {
	fn from(value: f64) -> Self { Self::Number(value.into()) }
}

impl From<String> for Wire {
	fn from(value: String) -> Self { Self::String(value) }
}

impl From<Vec<Self>> for Wire {
	fn from(value: Vec<Self>) -> Self { Self::List(value) }
}

impl From<BTreeMap<WireKey<'static>, Self>> for Wire {
	fn from(value: BTreeMap<WireKey<'static>, Self>) -> Self { Self::Dict(value) }
}

impl From<Id> for Wire {
	fn from(value: Id) -> Self { Self::Id(value) }
}

impl From<UrlBuf> for Wire {
	fn from(value: UrlBuf) -> Self { Self::Url(value) }
}

impl From<Vec<u8>> for Wire {
	fn from(value: Vec<u8>) -> Self { Self::Bytes(value) }
}

impl Wire {
	pub fn get<'a>(&'a self, key: &'a str) -> Option<&'a Self> {
		match self {
			Self::List(l) => l.get(key.parse::<usize>().ok()?),
			Self::Dict(d) => {
				let integer = key.parse().ok().and_then(|i: i64| d.get(&i.into()));
				integer.or_else(|| d.get(&key.into()))
			}
			_ => None,
		}
	}

	pub fn encode(&self, writer: &mut impl fmt::Write) -> fmt::Result {
		Encoder::new(writer).encode(self)
	}

	pub(crate) fn decode(bytes: &[u8]) -> Result<Self> { Decoder::new(bytes).decode() }
}

use std::hash::{BuildHasher, Hash};

use data_encoding::BASE32_NOPAD;
use mlua::UserDataMethods;
use yazi_shared::{domain::Domain, id::Id, path::{PathBufDyn, PathDyn}, url::{AsUrl, Url, UrlBuf, UrlBufInventory}};
use yazi_shim::Twox128;

use crate::{file::FileSig, stat::Stat};

pub trait FsHash64: Hash {
	fn hash_id(&self) -> Id { self.hash_u64().into() }

	fn hash_u64(&self) -> u64 { foldhash::fast::FixedState::default().hash_one(self) }

	fn hash_u64_str<'a>(&self, buf: &'a mut [u8; 13]) -> &'a str {
		BASE32_NOPAD.encode_mut_str(&self.hash_u64().to_be_bytes(), buf)
	}
}

impl FsHash64 for PathDyn<'_> {}

impl FsHash64 for PathBufDyn {}

impl FsHash64 for Url<'_> {}

impl FsHash64 for UrlBuf {}

impl FsHash64 for FileSig<'_> {}

impl<A: Hash, B: Hash, C: Hash> FsHash64 for (A, B, C) {}

// Hash128
pub trait FsHash128 {
	fn hash_u128(&self) -> u128;

	fn hash_u128_str<'a>(&self, buf: &'a mut [u8; 26]) -> &'a str {
		BASE32_NOPAD.encode_mut_str(&self.hash_u128().to_be_bytes(), buf)
	}
}

impl FsHash128 for Url<'_> {
	fn hash_u128(&self) -> u128 {
		let mut h = Twox128::default();
		self.auth().hash(&mut h);
		for c in self.loc().components() {
			c.hash(&mut h);
		}
		h.finish_128()
	}
}

impl FsHash128 for UrlBuf {
	fn hash_u128(&self) -> u128 { self.as_url().hash_u128() }
}

impl FsHash128 for Domain<'_> {
	fn hash_u128(&self) -> u128 {
		let mut h = Twox128::default();
		self.hash(&mut h);
		h.finish_128()
	}
}

impl FsHash128 for Stat {
	fn hash_u128(&self) -> u128 {
		let mut h = Twox128::default();

		self.len.hash(&mut h);
		self.btime_dur().ok().map(|d| d.as_nanos()).hash(&mut h);
		self.mtime_dur().ok().map(|d| d.as_nanos()).hash(&mut h);

		h.finish_128()
	}
}

impl FsHash128 for FileSig<'_> {
	fn hash_u128(&self) -> u128 {
		let mut h = Twox128::default();
		self.hash(&mut h);
		h.finish_128()
	}
}

// --- Inject
inventory::submit! {
	UrlBufInventory {
		register: |registry| {
			registry.add_method("hash", |lua, me, long: bool| {
				Ok(if long {
					lua.create_string(me.hash_u128_str(&mut [0; 26]))
				} else {
					lua.create_string(me.hash_u64_str(&mut [0; 13]))
				})
			});
		}
	}
}

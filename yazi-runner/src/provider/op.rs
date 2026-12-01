use mlua::{Lua, Table};
use strum::AsRefStr;
use tokio::sync::mpsc;
use yazi_binding::MpscRx;
use yazi_fs::{engine::{Attrs, Demand}, file::File, stat::Stat};
use yazi_shared::{id::Id, path::PathBufDyn, url::UrlBuf};

use super::{Handle, ProvideChunk, ProvidePeer};

#[derive(AsRefStr)]
#[strum(serialize_all = "PascalCase")]
pub enum ProvideOp {
	Capabilities,
	Domains,
	Reroute { url: UrlBuf },
	Absolute { url: UrlBuf },
	Canonicalize { url: UrlBuf },
	Casefold { url: UrlBuf },
	Lstat { url: UrlBuf },
	Stat { url: UrlBuf, handle: Option<Handle> },
	ReadDir { url: UrlBuf },
	Prepare { to: UrlBuf, from: UrlBuf, stat: Stat, force: bool },
	Revalidate { file: File },
	File { url: UrlBuf, handle: Option<Handle> },
	Open { url: UrlBuf, attrs: Attrs, demand: Demand },
	CreateDir { url: UrlBuf },
	CreateDirAll { url: UrlBuf },
	CreateFile { url: UrlBuf },
	CreateFileNew { url: UrlBuf },
	Hardlink { from: UrlBuf, to: PathBufDyn, follow: bool },
	ReadLink { url: UrlBuf },
	RemoveDir { url: UrlBuf },
	RemoveDirAll { url: UrlBuf },
	RemoveFile { url: UrlBuf },
	Rename { from: UrlBuf, to: UrlBuf },
	SameEntry { url: UrlBuf, other: UrlBuf },
	SameFile { url: UrlBuf, other: UrlBuf },
	SymlinkDir { original: Vec<u8>, url: UrlBuf, force: bool },
	SymlinkFile { original: Vec<u8>, url: UrlBuf, force: bool },
	Trash { url: UrlBuf },
	Read { url: UrlBuf, handle: Handle, offset: u64 },
	// Write chunks carry requested positions, its ACKs carry actual end positions.
	Write { url: UrlBuf, handle: Handle, stream: mpsc::Receiver<ProvideChunk> },
	Close { url: UrlBuf, handle: Handle },
	CopyTo { from: UrlBuf, to: UrlBuf, peer: ProvidePeer, attrs: Attrs, replace: bool },
	CopyFrom { from: UrlBuf, to: UrlBuf, peer: ProvidePeer, attrs: Attrs, replace: bool },
	MoveTo { from: UrlBuf, to: UrlBuf, peer: ProvidePeer, attrs: Attrs, follow: bool },
	MoveFrom { from: UrlBuf, to: UrlBuf, peer: ProvidePeer, attrs: Attrs, follow: bool },
	SetLen { url: UrlBuf, size: u64, handle: Handle },
	SetAttrs { url: UrlBuf, attrs: Attrs, handle: Option<Handle> },
}

impl ProvideOp {
	pub(super) fn into_table(self, lua: &Lua) -> mlua::Result<Table> {
		let t = lua.create_table()?;
		t.raw_set("op", self.as_ref())?;

		match self {
			Self::Capabilities | Self::Domains => {}
			Self::Revalidate { file } => t.raw_set("file", file)?,

			Self::Reroute { url }
			| Self::Absolute { url }
			| Self::Canonicalize { url }
			| Self::Casefold { url }
			| Self::Lstat { url }
			| Self::ReadDir { url }
			| Self::CreateDir { url }
			| Self::CreateDirAll { url }
			| Self::CreateFile { url }
			| Self::CreateFileNew { url }
			| Self::ReadLink { url }
			| Self::RemoveDir { url }
			| Self::RemoveDirAll { url }
			| Self::RemoveFile { url }
			| Self::Trash { url } => t.raw_set("url", url)?,

			Self::Stat { url, handle } | Self::File { url, handle } => {
				t.raw_set("url", url)?;
				handle.map(|h| h.into_table(&t)).transpose()?;
			}
			Self::Open { url, attrs, demand } => {
				t.raw_set("url", url)?;
				t.raw_set("attrs", attrs)?;
				t.raw_set("demand", demand)?;
			}
			Self::Hardlink { from, to, follow } => {
				t.raw_set("from", from)?;
				t.raw_set("to", to)?;
				t.raw_set("follow", follow)?;
			}
			Self::Prepare { to, from, stat, force } => {
				t.raw_set("to", to)?;
				t.raw_set("from", from)?;
				t.raw_set("stat", stat)?;
				t.raw_set("force", force)?;
			}
			Self::Rename { from, to } => {
				t.raw_set("from", from)?;
				t.raw_set("to", to)?;
			}
			Self::SameEntry { url, other } | Self::SameFile { url, other } => {
				t.raw_set("url", url)?;
				t.raw_set("other", other)?;
			}
			Self::SymlinkDir { original, url, force } | Self::SymlinkFile { original, url, force } => {
				t.raw_set("original", lua.create_external_string(original)?)?;
				t.raw_set("url", url)?;
				t.raw_set("force", force)?;
			}
			Self::Read { url, handle, offset } => {
				t.raw_set("url", url)?;
				t.raw_set("offset", Id(offset))?;
				handle.into_table(&t)?;
			}
			Self::Write { url, handle, stream } => {
				t.raw_set("url", url)?;
				t.raw_set("stream", MpscRx(stream))?;
				handle.into_table(&t)?;
			}
			Self::Close { url, handle } => {
				t.raw_set("url", url)?;
				handle.into_table(&t)?;
			}
			Self::CopyTo { from, to, peer, attrs, replace }
			| Self::CopyFrom { from, to, peer, attrs, replace } => {
				t.raw_set("from", from)?;
				t.raw_set("to", to)?;
				t.raw_set("peer", peer)?;
				t.raw_set("attrs", attrs)?;
				t.raw_set("replace", replace)?;
			}
			Self::MoveTo { from, to, peer, attrs, follow }
			| Self::MoveFrom { from, to, peer, attrs, follow } => {
				t.raw_set("from", from)?;
				t.raw_set("to", to)?;
				t.raw_set("peer", peer)?;
				t.raw_set("attrs", attrs)?;
				t.raw_set("follow", follow)?;
			}
			Self::SetLen { url, size, handle } => {
				t.raw_set("url", url)?;
				t.raw_set("size", Id(size))?;
				handle.into_table(&t)?;
			}
			Self::SetAttrs { url, attrs, handle } => {
				t.raw_set("url", url)?;
				t.raw_set("attrs", attrs)?;
				handle.map(|h| h.into_table(&t)).transpose()?;
			}
		}

		Ok(t)
	}
}

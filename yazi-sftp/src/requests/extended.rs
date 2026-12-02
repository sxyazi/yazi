use std::{borrow::Cow, fmt::Debug};

use serde::{Deserialize, Serialize};

use crate::{AsSftpPath, SftpPath};

#[derive(Debug, Deserialize, Serialize)]
pub struct Extended<'a, D> {
	pub(crate) id: u32,
	request:       Cow<'a, str>,
	data:          D,
}

impl<D: ExtendedData> Extended<'_, D> {
	pub(crate) fn new<'a, R>(request: R, data: D) -> Extended<'a, D>
	where
		R: Into<Cow<'a, str>>,
	{
		Extended { id: 0, request: request.into(), data }
	}

	pub(crate) fn len(&self) -> usize {
		size_of_val(&self.id) + 4 + self.request.len() + self.data.len()
	}
}

// --- Data
pub trait ExtendedData: Debug + Serialize + for<'de> Deserialize<'de> {
	fn len(&self) -> usize;
}

// --- POSIX Rename
#[derive(Debug, Deserialize, Serialize)]
pub struct ExtendedRename<'a> {
	from: SftpPath<'a>,
	to:   SftpPath<'a>,
}

impl<'a> ExtendedRename<'a> {
	pub(crate) fn new<F, T>(from: F, to: T) -> Self
	where
		F: AsSftpPath<'a>,
		T: AsSftpPath<'a>,
	{
		Self { from: from.as_sftp_path(), to: to.as_sftp_path() }
	}
}

impl ExtendedData for ExtendedRename<'_> {
	fn len(&self) -> usize { 4 + self.from.len() + 4 + self.to.len() }
}

// --- Fsync
#[derive(Debug, Deserialize, Serialize)]
pub struct ExtendedFsync<'a> {
	handle: Cow<'a, str>,
}

impl<'a> ExtendedFsync<'a> {
	pub(crate) fn new(handle: impl Into<Cow<'a, str>>) -> Self { Self { handle: handle.into() } }
}

impl ExtendedData for ExtendedFsync<'_> {
	fn len(&self) -> usize { 4 + self.handle.len() }
}

// --- Hardlink
#[derive(Debug, Deserialize, Serialize)]
pub struct ExtendedHardlink<'a> {
	original: SftpPath<'a>,
	link:     SftpPath<'a>,
}

impl<'a> ExtendedHardlink<'a> {
	pub(crate) fn new<O, L>(original: O, link: L) -> Self
	where
		O: AsSftpPath<'a>,
		L: AsSftpPath<'a>,
	{
		Self { original: original.as_sftp_path(), link: link.as_sftp_path() }
	}
}

impl ExtendedData for ExtendedHardlink<'_> {
	fn len(&self) -> usize { 4 + self.original.len() + 4 + self.link.len() }
}

// --- Copy data
#[derive(Debug, Deserialize, Serialize)]
pub struct ExtendedCopyData<'a> {
	src:        Cow<'a, str>,
	src_offset: u64,
	len:        u64,
	dst:        Cow<'a, str>,
	dst_offset: u64,
}

impl<'a> ExtendedCopyData<'a> {
	pub(crate) fn new(src: &'a str, dst: &'a str, offset: u64, len: u64) -> Self {
		Self { src: src.into(), src_offset: offset, len, dst: dst.into(), dst_offset: offset }
	}
}

impl ExtendedData for ExtendedCopyData<'_> {
	fn len(&self) -> usize {
		4 + self.src.len()
			+ size_of_val(&self.src_offset)
			+ size_of_val(&self.len)
			+ 4
			+ self.dst.len()
			+ size_of_val(&self.dst_offset)
	}
}

// --- Limits
#[derive(Debug, Deserialize, Serialize)]
pub struct ExtendedLimits;

impl ExtendedData for ExtendedLimits {
	fn len(&self) -> usize { 0 }
}

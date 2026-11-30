use std::io;

use serde::{Deserialize, Serialize};
use strum::{EnumIs, EnumString, IntoStaticStr};

#[derive(
	Clone,
	Copy,
	Debug,
	Deserialize,
	EnumIs,
	EnumString,
	Eq,
	IntoStaticStr,
	PartialEq,
	Serialize,
	thiserror::Error,
)]
pub enum ExtendedKind {
	/// Symlinking over an existing file `b` would make `b` point back to itself:
	///
	/// - Direct: symlink `b` to `b` (`b -> b`).
	/// - Indirect: symlink `a` to `b` (`b -> a`), if `a -> b` or `a -> x -> b` already exists.
	#[error("Symbolic link would point to itself")]
	SelfSymlink,
}

impl From<ExtendedKind> for io::Error {
	fn from(kind: ExtendedKind) -> Self { Self::other(kind) }
}

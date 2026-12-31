use std::ffi::OsStr;

use crate::Ownable;

pub trait OptionExt<T> {
	fn owned(self) -> Option<T::Owned>
	where
		T: Ownable;

	fn non_empty(self) -> Option<T>
	where
		T: AsRef<OsStr>;
}

impl<T> OptionExt<T> for Option<T> {
	fn owned(self) -> Option<T::Owned>
	where
		T: Ownable,
	{
		self.map(Ownable::own)
	}

	fn non_empty(self) -> Option<T>
	where
		T: AsRef<OsStr>,
	{
		self.filter(|s| !s.as_ref().is_empty())
	}
}

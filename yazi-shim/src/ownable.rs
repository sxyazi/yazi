pub trait Ownable {
	type Owned;

	fn own(self) -> Self::Owned;
}

impl<T: ?Sized + ToOwned> Ownable for &T {
	type Owned = T::Owned;

	fn own(self) -> Self::Owned { self.to_owned() }
}

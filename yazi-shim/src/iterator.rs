pub trait IteratorExt: Iterator + Sized {
	fn owned<T>(self) -> impl Iterator<Item = T>
	where
		Self::Item: Into<T>,
	{
		self.map(Into::into)
	}
}

impl<I: Iterator> IteratorExt for I {}

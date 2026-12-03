pub trait StrExt {
	fn non_empty(&self) -> Option<&str>;
}

impl StrExt for str {
	fn non_empty(&self) -> Option<&str> { (!self.is_empty()).then_some(self) }
}

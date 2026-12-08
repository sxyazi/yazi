use crate::bytes::BytesExt;

pub trait StrExt {
	fn kebab_cased(&self) -> bool;

	fn non_empty(&self) -> Option<&str>;
}

impl StrExt for str {
	fn kebab_cased(&self) -> bool { self.as_bytes().kebab_cased() }

	fn non_empty(&self) -> Option<&str> { (!self.is_empty()).then_some(self) }
}

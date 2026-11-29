#[macro_export]
macro_rules! ok_or_not_found {
	($result:expr, $error:ident => $not_found:expr) => {
		match ($result).map_err(::std::io::Error::from) {
			Ok(v) => v,
			Err($error) if $error.kind() == ::std::io::ErrorKind::NotFound => $not_found,
			Err(e) => Err(e)?,
		}
	};
	($result:expr, $not_found:expr) => {
$crate::ok_or_not_found!($result, e => $not_found)
	};
	($result:expr) => {
		$crate::ok_or_not_found!($result, Default::default())
	};
}

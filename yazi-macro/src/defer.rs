/// Runs cleanup when the surrounding scope exits.
#[macro_export]
macro_rules! defer {
	($($body:tt)*) => {
		let _defer = ::std::mem::DropGuard::new((), |()| {
			let _ = { $($body)* };
		});
	};
}

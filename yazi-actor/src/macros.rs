#[macro_export]
macro_rules! act {
	($layer:ident : $name:ident, $cx:ident, $action:expr) => {
		$crate::delegate!(@form $cx, $action).and_then(|form| {
			$cx.level += 1;
			let result = $crate::delegate!(@run $layer:$name, $cx, form);
			$cx.level -= 1;
			result
		})
	};
	($layer:ident : $name:ident, $cx:expr, $action:expr) => {{
		let cx = &mut $cx;
		$crate::act!($layer:$name, cx, $action)
	}};
	($layer:ident : $name:ident, $cx:expr) => {{
		let cx = &mut *$cx;
		$crate::act!($layer:$name, cx, <$crate::act!($layer:$name) as $crate::Actor>::Form::default())
	}};
	($layer:ident : $name:ident) => {
		$crate::paste::paste! { $crate::$layer::[<$name:camel>] }
	};

	($name:ident, $cx:expr, $action:expr) => {
		$crate::delegate!(@form $cx, $action).and_then(|opt| $cx.$name(opt))
	};
	($name:ident, $cx:expr) => {
		$cx.$name(Default::default())
	};
}

/// Run another actor at the caller's level, preserving its source.
#[macro_export]
macro_rules! delegate {
	($layer:ident : $name:ident, $cx:ident, $action:expr) => {
		$crate::delegate!(@form $cx, $action)
			.and_then(|form| $crate::delegate!(@run $layer:$name, $cx, form))
	};

	(@run $layer:ident : $name:ident, $cx:ident, $form:ident) => {{
		type Actor = $crate::act!($layer:$name);

		#[cfg(debug_assertions)]
		$cx.backtrace.push(concat!(stringify!($layer), ":", stringify!($name)));

		let kind = <Actor as $crate::Actor>::hook($cx, &$form);
		let result = if let Some(hook) = kind.and_then($crate::core::Preflight::new) {
			hook.run($crate::yazi_parser::spark!($layer:$name, $form), $cx)
		} else {
			Ok($form)
		}
		.and_then(|form| <Actor as $crate::Actor>::act($cx, form));

		#[cfg(debug_assertions)]
		$cx.backtrace.pop();

		result
	}};
	(@form $cx:expr, $action:expr) => {
		yazi_shared::event::FromAction::from_action($action, &*$cx)
	};
}

#[macro_export]
macro_rules! confirm {
	($cx:ident, $cfg:expr) => {{
		let token = yazi_shared::CompletionToken::default();
		let form = $crate::yazi_parser::confirm::ShowForm { cfg: $cfg, token: token.clone() };
		$crate::act!(confirm:show, $cx, form).map(|_| token)
	}};
}

#[macro_export]
macro_rules! input {
	($cx:ident, $opt:expr) => {{
		use yazi_dds::Pubsub;
		use yazi_shim::strum::IntoStr;

		let (tx, rx) = ::tokio::sync::mpsc::unbounded_channel();
		let opt = $opt.with_cb(move |event| {
			yazi_macro::log_if_err!(Pubsub::pub_after_input((&event).into_str(), event.value()));
			tx.send(event).ok();
		});

		$crate::act!(input:show, $cx, opt).map(|_| rx)
	}};
}

use std::ops::Deref;

use mlua::{AnyUserData, UserData, UserDataFields};
use yazi_shim::mlua::CacheableFields;
use yazi_widgets::input::InputArc;

use super::Lives;

pub(super) struct InputAlt(InputArc);

impl Deref for InputAlt {
	type Target = InputArc;

	fn deref(&self) -> &Self::Target { &self.0 }
}

impl InputAlt {
	pub(super) fn make(inner: InputArc) -> mlua::Result<AnyUserData> {
		Lives::scoped_userdata(Self(inner))
	}
}

impl UserData for InputAlt {
	fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
		let mut fields = CacheableFields::new(fields);

		fields.add_cached_field("value", |lua, me| lua.create_string(me.lock().value()));
	}
}

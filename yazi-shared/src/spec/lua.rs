use mlua::{IntoLua, UserData, UserDataFields, UserDataRegistry};
use yazi_shim::{mlua::CacheableFields, strum::IntoStr};

use crate::spec::{Spec, SpecInventory};

impl UserData for Spec {
	fn register(registry: &mut UserDataRegistry<Self>) {
		let mut fields = CacheableFields::new(registry);

		fields.add_cached_field("kind", |_, me| Ok(me.kind.into_str()));
		fields.add_cached_field("scheme", |lua, me| (&me.scheme).into_lua(lua));
		fields.add_cached_field("domain", |lua, me| (&me.domain).into_lua(lua));
		fields.add_cached_field("data", |lua, me| me.view.data().into_lua(lua));
		fields.add_field_method_get("is_local", |_, me| Ok(me.is_local()));
		fields.add_field_method_get("is_regular", |_, me| Ok(me.kind.is_regular()));
		fields.add_field_method_get("is_view", |_, me| Ok(me.kind.is_view()));

		for inv in inventory::iter::<SpecInventory> {
			(inv.register)(&mut fields);
		}
	}
}

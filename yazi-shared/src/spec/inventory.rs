use mlua::UserDataRegistry;
use yazi_shim::mlua::CacheableFields;

use crate::spec::Spec;

pub struct SpecInventory {
	pub register: fn(&mut CacheableFields<'_, UserDataRegistry<Spec>>),
}

inventory::collect!(SpecInventory);

use std::io;

use mlua::{Function, IntoLua, IntoLuaMulti, Lua, Value};
use yazi_binding::{Composer, ComposerGet, runtime, runtime::{Runtime, RuntimeCo}};
use yazi_emulator::{Dimension, EMULATOR};
use yazi_shim::fs::Error;
use yazi_term::dnd::DropReceiver;

pub(super) fn term() -> Composer<ComposerGet> {
	fn get(lua: &Lua, key: &[u8]) -> mlua::Result<Value> {
		match key {
			b"light" => light(lua)?.into_lua(lua),
			b"cell_size" => cell_size(lua)?.into_lua(lua),
			b"read_drop" => read_drop(lua)?.into_lua(lua),
			_ => Ok(Value::Nil),
		}
	}

	Composer::new(get)
}

fn light(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|lua, ()| EMULATOR.light().into_lua(lua))
}

fn cell_size(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|lua, ()| {
		if let Some(s) = Dimension::cell_size() {
			s.into_lua_multi(lua)
		} else {
			().into_lua_multi(lua)
		}
	})
}

fn read_drop(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (mime, idx, f): (u32, u32, Function)| async move {
		let rt = Runtime::from(&*runtime!(lua)?);

		match DropReceiver::recv(mime, idx, async |batch| {
			RuntimeCo::new(&rt, &lua, f.call_async(batch)).await.map(drop).map_err(io::Error::other)
		})
		.await
		{
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

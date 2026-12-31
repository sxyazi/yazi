use std::ops::{Deref, DerefMut};

use mlua::{IntoLua, Lua, UserDataFields, Value};

pub struct CacheableFields<'a, F> {
	fields: &'a mut F,
	index:  usize,
}

impl<F> Deref for CacheableFields<'_, F> {
	type Target = F;

	fn deref(&self) -> &Self::Target { self.fields }
}

impl<F> DerefMut for CacheableFields<'_, F> {
	fn deref_mut(&mut self) -> &mut Self::Target { self.fields }
}

impl<'a, F> CacheableFields<'a, F> {
	pub fn new(fields: &'a mut F) -> Self { Self { fields, index: 0 } }

	fn next(&mut self) -> usize {
		self.index += 1;
		self.index
	}

	pub fn add_cached_field<S, R>(&mut self, key: &str, compute: fn(&Lua, &S) -> mlua::Result<R>)
	where
		S: 'static,
		R: IntoLua + 'static,
		F: UserDataFields<S>,
	{
		let index = self.next();

		self.add_field_function_get(key, move |lua, ud| match ud.nth_user_value::<Value>(index)? {
			v if is_alive(&v) => Ok(v),
			old => {
				let new = compute(lua, &*ud.borrow::<S>()?)?.into_lua(lua)?;
				if !old.is_nil() || !new.is_nil() {
					ud.set_nth_user_value(index, &new)?;
				}
				Ok(new)
			}
		});
	}

	pub fn add_cached_field_mut<S, R>(
		&mut self,
		key: &str,
		compute: fn(&Lua, &mut S) -> mlua::Result<R>,
	) where
		S: 'static,
		R: IntoLua + 'static,
		F: UserDataFields<S>,
	{
		let index = self.next();

		self.add_field_function_get(key, move |lua, ud| match ud.nth_user_value::<Value>(index)? {
			Value::Error(e) => Err(*e),
			v if is_alive(&v) => Ok(v),
			old => {
				let new = compute(lua, &mut *ud.borrow_mut::<S>()?)
					.and_then(|r| r.into_lua(lua))
					.unwrap_or_else(|e| Value::Error(Box::new(e)));

				if !old.is_nil() || !new.is_nil() {
					ud.set_nth_user_value(index, &new)?;
				}
				Ok(new)
			}
		});
	}

	pub fn add_static_field<S, R>(&mut self, key: &str, compute: fn(&Lua, &S) -> mlua::Result<R>)
	where
		S: 'static,
		R: IntoLua + 'static,
		F: UserDataFields<S>,
	{
		let index = self.next();

		self.add_field_function_get(key, move |lua, ud| match ud.nth_user_value::<Value>(index)? {
			Value::Nil => {
				let v = compute(lua, &*ud.borrow::<S>()?)?.into_lua(lua)?;
				if !v.is_nil() {
					ud.set_nth_user_value(index, &v)?;
				}
				Ok(v)
			}
			v => Ok(v),
		});
	}
}

fn is_alive(v: &Value) -> bool {
	match v {
		Value::Nil => false,
		Value::UserData(ud) => ud.type_id().is_some(),
		_ => true,
	}
}

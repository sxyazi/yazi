use std::{cell::RefCell, ops::Deref, sync::Arc};

use mlua::{AnyUserData, IntoLua, Lua, MetaMethod, Table, UserData, UserDataMethods, Value};
use parking_lot::{ArcMutexGuard, Mutex, RawMutex};
use ratatui_core::{buffer::Buffer, layout::Rect, widgets::Widget};
use yazi_binding::{elements::{Area, Spatial}, impl_area_method};

use crate::input::{Input, InputEvent, InputOpt, InputStyles};

thread_local! {
	static FOCUSED: RefCell<Option<InputArc>> = const { RefCell::new(None) };
}

#[derive(Clone, Debug)]
pub struct InputArc {
	area:  Area,
	inner: Arc<Mutex<Input>>,
}

impl Deref for InputArc {
	type Target = Arc<Mutex<Input>>;

	fn deref(&self) -> &Self::Target { &self.inner }
}

impl InputArc {
	pub fn compose(lua: &Lua, styles: InputStyles, cb: fn(InputEvent)) -> mlua::Result<Value> {
		let new = lua.create_function(move |_, (_, mut opt): (Table, InputOpt)| {
			opt.styles.normal = opt.styles.normal.or(styles.normal);
			opt.styles.hint = opt.styles.hint.or(styles.hint);
			opt.styles.selected = opt.styles.selected.or(styles.selected);
			opt.styles.blink = opt.styles.blink.or(styles.blink);
			Ok(Self::from(Input::new(opt.with_cb(cb))?))
		})?;

		let input = lua.create_table()?;
		input.set_metatable(Some(lua.create_table_from([(MetaMethod::Call.name(), new)])?))?;
		input.into_lua(lua)
	}

	pub fn has_focus() -> bool { FOCUSED.with_borrow(Option::is_some) }

	pub fn focused() -> Option<Self> { FOCUSED.with_borrow(Clone::clone) }

	pub fn lock_focused() -> Option<ArcMutexGuard<RawMutex, Input>> {
		FOCUSED.with_borrow(|current| current.as_deref().map(Mutex::lock_arc))
	}
}

impl From<Input> for InputArc {
	fn from(input: Input) -> Self {
		Self { area: Default::default(), inner: Arc::new(Mutex::new(input)) }
	}
}

impl TryFrom<&AnyUserData> for InputArc {
	type Error = mlua::Error;

	fn try_from(value: &AnyUserData) -> Result<Self, Self::Error> {
		Ok(value.borrow::<Self>()?.clone())
	}
}

impl Spatial for InputArc {
	fn area(&self) -> Area { self.area }

	fn set_area(&mut self, area: Area) { self.area = area; }
}

impl Widget for &InputArc {
	fn render(self, rect: Rect, buf: &mut Buffer) {
		let mut guard = self.lock();
		guard.repos(rect);
		guard.render(rect, buf)
	}
}

impl UserData for InputArc {
	fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
		impl_area_method!(methods);

		methods.add_function("focus", |_, (ud, focus): (AnyUserData, bool)| {
			let input = ud.borrow::<Self>()?;
			FOCUSED.with_borrow_mut(|current| {
				if focus {
					*current = Some(input.clone());
				} else {
					current.take_if(|a| Arc::ptr_eq(a, &input));
				}
			});
			Ok(ud)
		});
	}
}

use mlua::Table;
use yazi_macro::impl_data_any;
use yazi_shared::scope::{Scope, ScopeLike, ScopeRef};
use yazi_widgets::Renderable;

#[derive(Clone, Debug)]
pub struct SpotLock {
	pub(crate) scope: Scope,

	pub data: Vec<Renderable>,
}

impl_data_any!(SpotLock);

impl TryFrom<Table> for SpotLock {
	type Error = mlua::Error;

	fn try_from(t: Table) -> Result<Self, Self::Error> {
		Ok(Self {
			scope: t.raw_get::<ScopeRef>("scope")?.to_scope(),

			data: Default::default(),
		})
	}
}

impl SpotLock {
	pub fn active_mut(lock: &mut Option<Self>) -> Option<&mut Self> {
		lock.as_mut().filter(|l| !l.scope().is_cancelled())
	}

	pub fn table(&self) -> Option<&yazi_binding::elements::Table> {
		self.data.iter().rev().find_map(|r| match r {
			Renderable::Table(t) => Some(t.as_ref()),
			_ => None,
		})
	}

	pub fn table_mut(&mut self) -> Option<&mut yazi_binding::elements::Table> {
		self.data.iter_mut().rev().find_map(|r| match r {
			Renderable::Table(t) => Some(t.as_mut()),
			_ => None,
		})
	}

	pub fn len(&self) -> Option<usize> { Some(self.table()?.len()) }

	pub fn selected(&self) -> Option<usize> { self.table()?.selected() }
}

impl ScopeLike for SpotLock {
	fn scope(&self) -> &Scope { &self.scope }
}

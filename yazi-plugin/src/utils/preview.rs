use mlua::{ExternalError, FromLua, Function, IntoLuaMulti, Lua, Table, Value};
use yazi_binding::elements::Rect;
use yazi_core::{Highlighter, MgrProxy, tab::PreviewLock};
use yazi_fs::{FsHash64, file::FileRef};
use yazi_runner::previewer::PeekError;
use yazi_shared::scope::{ScopeLike, ScopeRef};
use yazi_shim::fs::Error;
use yazi_widgets::Renderable;

use super::Utils;

impl Utils {
	// TODO:
	// return (Text?, PeekError?) instead of (String, usize?) to align with other
	// APIs, and allow users to use the Text for more flexible preview
	pub(super) fn preview_code(lua: &Lua) -> mlua::Result<Function> {
		lua.create_async_function(|lua, t: Table| async move {
			let (path, url) =
				t.raw_get::<FileRef>("file")?.map(|f| (f.content_path().into_owned(), f.url.hash_id()))?;
			let skip = t.raw_get("skip")?;
			let scope = t.raw_get::<ScopeRef>("scope")?.to_scope();
			let area: Rect = t.raw_get("area")?;

			let inner = match Highlighter::oneshot(path, skip, *area, &scope).await {
				Ok(text) => text,
				Err(e @ PeekError::Exceeded(max)) => return (e, max).into_lua_multi(&lua),
				Err(e) => return e.into_lua_multi(&lua),
			};

			MgrProxy::update_peeked(scope, PreviewLock {
				url,
				area,
				data: vec![Renderable::Text(inner.into()).with_area(area)],
			});
			().into_lua_multi(&lua)
		})
	}

	pub(super) fn preview_widget(lua: &Lua) -> mlua::Result<Function> {
		lua.create_async_function(|lua, (t, value): (Table, Value)| async move {
			let scope = t.raw_get::<ScopeRef>("scope")?.to_scope();
			let url = t.raw_get::<FileRef>("file")?.map(|f| f.url.hash_id())?;
			let area: Rect = t.raw_get("area")?;

			let data = match value {
				Value::Nil => vec![],
				Value::Table(_) => Vec::from_lua(value, &lua)?,
				Value::UserData(ud) => match Renderable::try_from(&ud) {
					Ok(r) => vec![r],
					Err(e) => {
						let err = ud.take::<Error>().map_err(|_| e)?;
						vec![
							Renderable::Clear(Default::default()).with_area(area),
							Renderable::from(err).with_area(area),
						]
					}
				},
				_ => Err("preview widget must be a renderable element or a table of them".into_lua_err())?,
			};

			MgrProxy::update_peeked(scope, PreviewLock { url, area, data });
			Ok(())
		})
	}
}

use std::{borrow::Cow, str::FromStr};

use mlua::{BorrowedBytes, ExternalError, Function, IntoLua, IntoLuaMulti, Lua, LuaString, Table, Value};
use yazi_binding::{Composer, ComposerGet, runtime, runtime::{Runtime, RuntimeCo}};
use yazi_config::Pattern;
use yazi_fs::{engine::{Attrs, DirReader, FileHolder}, file::File, files::Files, mounts::PARTITIONS, stat::Stat};
use yazi_shared::url::{UrlBuf, UrlCow, UrlLike, UrlRef};
use yazi_shim::fs::Error;
use yazi_vfs::{VfsStat, engine::{self, RwFile}};

use crate::fs::SizeCalculator;

pub(crate) fn compose() -> Composer<ComposerGet> {
	fn get(lua: &Lua, key: &[u8]) -> mlua::Result<Value> {
		match key {
			b"access" => access(lua)?,
			b"calc_size" => calc_size(lua)?,
			b"cha" => cha(lua)?, // TODO: remove
			b"clean_url" => clean_url(lua)?,
			b"copy" => copy(lua)?,
			b"copy_stream" => copy_stream(lua)?,
			b"create" => create(lua)?,
			b"create_dir" => create_dir(lua)?,
			b"create_dir_all" => create_dir_all(lua)?,
			b"create_file" => create_file(lua)?,
			b"create_file_new" => create_file_new(lua)?,
			b"cwd" => cwd(lua)?,
			b"expand_url" => expand_url(lua)?,
			b"file" => file(lua)?,
			b"hardlink" => hardlink(lua)?,
			b"lstat" => lstat(lua)?,
			b"move" => r#move(lua)?,
			b"move_stream" => move_stream(lua)?,
			b"op" => op(lua)?,
			b"partitions" => partitions(lua)?,
			b"prepare" => prepare(lua)?,
			b"prune_dir" => prune_dir(lua)?,
			b"read_dir" => read_dir(lua)?,
			b"read_link" => read_link(lua)?,
			b"remove" => remove(lua)?,
			b"remove_dir" => remove_dir(lua)?,
			b"remove_dir_all" => remove_dir_all(lua)?,
			b"remove_dir_stream" => remove_dir_stream(lua)?,
			b"remove_file" => remove_file(lua)?,
			b"rename" => rename(lua)?,
			b"reroute" => reroute(lua)?,
			b"safename" => safename(lua)?,
			b"set_attrs" => set_attrs(lua)?,
			b"stat" => stat(lua)?,
			b"symlink_dir" => symlink_dir(lua)?,
			b"symlink_file" => symlink_file(lua)?,
			b"trash" => return yazi_fs::trash::Trash.into_lua(lua),
			b"unique" => unique(lua)?,
			b"unique_dir" => unique_dir(lua)?,
			b"unique_file" => unique_file(lua)?,
			b"unique_with" => unique_with(lua)?,
			b"write" => write(lua)?,
			_ => return Ok(Value::Nil),
		}
		.into_lua(lua)
	}

	Composer::new(get)
}

fn access(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|_, demand: yazi_fs::engine::Demand| {
		Ok(demand.build::<yazi_vfs::engine::Demand>())
	})
}

fn calc_size(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		let it = if let Some(path) = url.as_local() {
			yazi_fs::engine::local::SizeCalculator::new(path).await.map(SizeCalculator::Local)
		} else {
			yazi_vfs::engine::SizeCalculator::new(&*url).await.map(SizeCalculator::Virtual)
		};

		Ok(it.map_err(Error::from))
	})
}

// TODO: remove
fn cha(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (url, follow): (UrlRef, bool)| async move {
		let stat = if follow { engine::stat(&*url).await } else { engine::lstat(&*url).await };

		Ok(stat.map_err(Error::from))
	})
}

fn clean_url(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|_, url: UrlRef| Ok(yazi_fs::path::clean_url(&*url)))
}

fn copy(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (from, to): (UrlRef, UrlRef)| async move {
		let result =
			async { engine::copy(&*from, &*to, Attrs::default(), false).await?.total().await }.await;
		Ok(result.map_err(Error::from))
	})
}

fn copy_stream(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(
		|_, (from, to, attrs, replace): (UrlRef, UrlRef, Attrs, bool)| async move {
			Ok(engine::copy(&*from, &*to, attrs, replace).await.map_err(Error::from))
		},
	)
}

fn move_stream(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(
		|_, (from, to, attrs, follow): (UrlRef, UrlRef, Attrs, bool)| async move {
			Ok(engine::r#move(&*from, &*to, attrs, follow).await.map_err(Error::from))
		},
	)
}

// TODO: remove
fn create(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (r#type, url): (BorrowedBytes, UrlRef)| async move {
		let result = match &*r#type {
			b"dir" => engine::create_dir(&*url).await,
			b"dir_all" => engine::create_dir_all(&*url).await,
			b"file" => engine::create_file(&*url).await.map(drop),
			b"file_new" => engine::create_file_new(&*url).await.map(drop),
			_ => Err("Creation type must be 'dir', 'dir_all', 'file', or 'file_new'".into_lua_err())?,
		};

		match result {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn create_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match engine::create_dir(&*url).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn create_dir_all(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match engine::create_dir_all(&*url).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn create_file(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::create_file(&*url).await.map_err(Error::from))
	})
}

fn create_file_new(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::create_file_new(&*url).await.map_err(Error::from))
	})
}

fn cwd(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|_, ()| Ok(std::env::current_dir().map(UrlBuf::from).map_err(Error::from)))
}

#[allow(irrefutable_let_patterns)]
fn expand_url(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|lua, value: Value| {
		use yazi_fs::path::expand_url;
		match &value {
			Value::String(s) => expand_url(UrlCow::try_from(&*s.as_bytes())?).into_owned().into_lua(lua),
			Value::UserData(ud) => {
				if let u = expand_url(&*ud.borrow::<UrlBuf>()?)
					&& u.is_owned()
				{
					u.into_owned().into_lua(lua)
				} else {
					Ok(value)
				}
			}
			_ => Err("must be a string or a Url".into_lua_err())?,
		}
	})
}

fn file(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::file(&*url).await.map_err(Error::from))
	})
}

fn hardlink(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (original, link): (UrlRef, UrlRef)| async move {
		match engine::hardlink(&*original, &*link, false, false).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn lstat(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::lstat(&*url).await.map_err(Error::from))
	})
}

fn r#move(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (from, to, follow): (UrlRef, UrlRef, bool)| async move {
		let result = async {
			let stat = if follow { Stat::from_url(&*from).await? } else { engine::lstat(&*from).await? };
			engine::r#move(&*from, &*to, stat, follow).await?.total().await
		}
		.await;

		Ok(result.map_err(Error::from))
	})
}

fn op(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|_, (name, t): (BorrowedBytes, Table)| match &*name {
		b"part" => super::FilesOp::part(t),
		b"done" => super::FilesOp::done(t),
		b"size" => super::FilesOp::size(t),
		b"rank" => super::FilesOp::rank(t),
		b"upsert" => super::FilesOp::upsert(t),
		_ => Err("Unknown operation".into_lua_err())?,
	})
}

fn partitions(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, ()| async move {
		if let Err(e) = yazi_fs::mounts::Partitions::ensure().await {
			return Ok(Err(Error::from(e)));
		}

		PARTITIONS
			.read()
			.iter()
			.filter(|&p| !p.systemic())
			.map(|p| {
				lua.create_table_from([
					("src", p.src.as_os_str().into_lua(&lua)?),
					("dst", p.dst.as_deref().into_lua(&lua)?),
					("label", p.label.as_deref().into_lua(&lua)?),
					("fstype", p.fstype.as_deref().into_lua(&lua)?),
					("capacity", p.capacity.into_lua(&lua)?),
					("external", p.external.into_lua(&lua)?),
					("removable", p.removable.into_lua(&lua)?),
				])
			})
			.collect::<mlua::Result<Vec<Table>>>()
			.map(Ok)
	})
}

fn prepare(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (to, options): (UrlRef, Table)| async move {
		let from: UrlRef = options.raw_get("from")?;
		let stat = options.raw_get("stat")?;
		let force = options.raw_get("force")?;

		Ok(engine::prepare(&*to, &*from, stat, force).await.map_err(Error::from))
	})
}

fn prune_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match engine::remove_dir_clean(&*url).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn read_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (dir, options): (UrlRef, Option<Table>)| async move {
		if let Some(options) = options {
			return read_dir_old(dir, options).await?.into_lua_multi(&lua);
		}

		match engine::read_dir(&*dir).await {
			Ok(it) => {
				let ud = lua.create_userdata(it)?;
				(ud.clone(), Value::Nil, Value::Nil, ud).into_lua_multi(&lua)
			}
			Err(e) => (Value::Nil, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

// TODO: remove
async fn read_dir_old(dir: UrlRef, options: Table) -> mlua::Result<Result<Files, Error>> {
	let pat = if let Ok(s) = options.raw_get::<LuaString>("glob") {
		Some(Pattern::from_str(&s.to_str()?)?)
	} else {
		None
	};

	let limit = options.raw_get("limit").unwrap_or(usize::MAX);
	let resolve = options.raw_get::<bool>("resolve")?;

	let mut it = match engine::read_dir(&*dir).await {
		Ok(it) => it,
		Err(e) => return Ok(Err(Error::from(e))),
	};

	let mut files = Files::default();
	while let Ok(Some(dent)) = it.next().await {
		let url = dent.url();
		if pat.as_ref().is_some_and(|p| !p.match_url(&url, p.is_dir)) {
			continue;
		}

		let file = if !resolve {
			File::from_dummy(url, dent.file_type().await.ok())
		} else if let Ok(file) = dent.file().await {
			file
		} else {
			File::from_dummy(url, dent.file_type().await.ok())
		};

		files.push(file);
		if files.len() == limit {
			break;
		}
	}

	Ok(Ok(files))
}

fn read_link(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::read_link(&*url).await.map_err(Error::from))
	})
}

// TODO: remove
fn remove(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (r#type, url): (BorrowedBytes, UrlRef)| async move {
		let result = match &*r#type {
			b"file" => engine::remove_file(&*url).await,
			b"dir" => engine::remove_dir(&*url).await,
			b"dir_all" => async { engine::remove_dir_all(&*url).await?.finish().await }.await,
			b"dir_clean" => engine::remove_dir_clean(&*url).await,
			_ => Err("Removal type must be 'file', 'dir', 'dir_all', or 'dir_clean'".into_lua_err())?,
		};

		match result {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn remove_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match engine::remove_dir(&*url).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn remove_dir_all(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match async { engine::remove_dir_all(&*url).await?.finish().await }.await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn remove_dir_stream(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::remove_dir_all(&*url).await.map_err(Error::from))
	})
}

fn remove_file(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, url: UrlRef| async move {
		match engine::remove_file(&*url).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn rename(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (from, to): (UrlRef, UrlRef)| async move {
		Ok(engine::rename(&*from, &*to).await.map_err(Error::from))
	})
}

fn reroute(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::reroute(&*url).await.map_err(Error::from))
	})
}

fn safename(lua: &Lua) -> mlua::Result<Function> {
	lua.create_function(|lua, s: LuaString| {
		let b = s.as_bytes();
		match yazi_fs::path::safename(&b) {
			Some(Cow::Borrowed(_)) => Ok(Some(s)),
			Some(Cow::Owned(s)) => lua.create_external_string(s).map(Some),
			None => Ok(None),
		}
	})
}

fn set_attrs(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (url, attrs): (UrlRef, Attrs)| async move {
		match engine::set_attrs(&*url, attrs).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

fn stat(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(engine::stat(&*url).await.map_err(Error::from))
	})
}

fn symlink_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(
		|lua, (url, original, force): (UrlRef, BorrowedBytes, bool)| async move {
			match engine::symlink_dir(&*url, original, force).await {
				Ok(()) => true.into_lua_multi(&lua),
				Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
			}
		},
	)
}

fn symlink_file(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(
		|lua, (url, original, force): (UrlRef, BorrowedBytes, bool)| async move {
			match engine::symlink_file(&*url, original, force).await {
				Ok(()) => true.into_lua_multi(&lua),
				Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
			}
		},
	)
}

// TODO: remove
fn unique(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, (r#type, url): (BorrowedBytes, UrlRef)| async move {
		let result = match &*r#type {
			b"dir" => yazi_vfs::unique_dir(url.clone()).await,
			b"file" => yazi_vfs::unique_file(url.clone()).await.map(RwFile::into_url),
			_ => Err("Type must be 'dir' or 'file'".into_lua_err())?,
		};

		Ok(result.map_err(Error::from))
	})
}

fn unique_dir(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(yazi_vfs::unique_dir(url.clone()).await.map_err(Error::from))
	})
}

fn unique_file(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|_, url: UrlRef| async move {
		Ok(yazi_vfs::unique_file(url.clone()).await.map_err(Error::from))
	})
}

fn unique_with(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (url, f): (UrlRef, Function)| async move {
		let rt = Runtime::from(&*runtime!(lua)?);

		match yazi_vfs::unique_file_with(url.clone(), async |u| {
			let values = RuntimeCo::new(&rt, &lua, f.call_async(u.clone())).await;
			match values.and_then(|v| lua.unpack_multi::<(bool, Option<Error>)>(v)) {
				Ok((true, _)) => Ok(Ok(())),
				Ok((false, Some(e))) => Err(e.into()),
				Ok((false, None)) => Ok(Err(mlua::Error::runtime("Expected an error from the callback"))),
				Err(err) => Ok(Err(err)),
			}
		})
		.await
		{
			Ok((url, result)) => result.map(|()| Ok(url)),
			Err(e) => Ok(Err(Error::from(e))),
		}
	})
}

fn write(lua: &Lua) -> mlua::Result<Function> {
	lua.create_async_function(|lua, (url, data): (UrlRef, BorrowedBytes)| async move {
		match engine::write(&*url, data).await {
			Ok(()) => true.into_lua_multi(&lua),
			Err(e) => (false, Error::from(e)).into_lua_multi(&lua),
		}
	})
}

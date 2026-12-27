use std::io;

use yazi_fs::{engine::{Attrs, Capabilities, Engine, Reroute, Transit}, file::File, identity::Sameness, remover::Removal, stat::Stat};
use yazi_shared::{domain::Domain, path::PathBufDyn, strand::AsStrand, url::{AsUrl, UrlBuf, UrlCow, UrlLike}};

use super::{Engines, ReadDir, RwFile, copier::Copier, lua::Lua, mover::Mover};

pub async fn absolute<'a, U>(url: &'a U) -> io::Result<UrlCow<'a>>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.absolute().await
}

pub async fn calculate<U>(url: U) -> io::Result<u64>
where
	U: AsUrl,
{
	let url = url.as_url();
	if let Some(path) = url.as_local() {
		yazi_fs::engine::local::SizeCalculator::total(path).await
	} else {
		super::SizeCalculator::total(url).await
	}
}

pub async fn canonicalize<U>(url: U) -> io::Result<UrlBuf>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.canonicalize().await
}

pub async fn reroute<U>(url: U) -> io::Result<Reroute>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.reroute().await
}

pub async fn capabilities<U>(url: U) -> io::Result<Capabilities>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.capabilities().await
}

pub async fn casefold<U>(url: U) -> io::Result<UrlBuf>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.casefold().await
}

pub async fn copy<U, V, A>(from: U, to: V, attrs: A, replace: bool) -> io::Result<Transit>
where
	U: AsUrl,
	V: AsUrl,
	A: Into<Attrs>,
{
	let (from, to) = (from.as_url(), to.as_url());
	let attrs = attrs.into();

	let mut rx = Engines::new(from).await?.copy_to(to, attrs, replace).await?;
	if rx.is_supported().await {
		return Ok(rx);
	}

	let mut rx = Engines::new(to).await?.copy_from(from, attrs, replace).await?;
	if rx.is_supported().await {
		return Ok(rx);
	}

	Ok(Copier::<Lua<'static>>::spawn(from.into(), to.into(), attrs, replace))
}

pub async fn create_dir<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.create_dir().await
}

pub async fn create_dir_all<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.create_dir_all().await
}

pub async fn create_file<U>(url: U) -> io::Result<RwFile>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.create_file().await
}

pub async fn create_file_new<U>(url: U) -> io::Result<RwFile>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.create_file_new().await
}

pub async fn file<U>(url: U) -> io::Result<File>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.file().await
}

pub async fn domains<U>(url: U) -> io::Result<Vec<Domain<'static>>>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.domains().await
}

pub async fn hardlink<U, V>(original: U, link: V, follow: bool, force: bool) -> io::Result<()>
where
	U: AsUrl,
	V: AsUrl,
{
	let (original, link) = (original.as_url(), link.as_url());
	if original.auth().same_service(link.auth()) {
		Engines::new(original).await?.hardlink(link.loc(), follow, force).await
	} else {
		Err(io::ErrorKind::CrossesDevices.into())
	}
}

pub async fn same_entry<U, V>(a: U, b: V) -> io::Result<Sameness>
where
	U: AsUrl,
	V: AsUrl,
{
	Engines::new(a.as_url()).await?.same_entry(b.as_url()).await
}

pub async fn same_file<U, V>(a: U, b: V) -> io::Result<Sameness>
where
	U: AsUrl,
	V: AsUrl,
{
	Engines::new(a.as_url()).await?.same_file(b.as_url()).await
}

pub async fn lstat<U>(url: U) -> io::Result<Stat>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.lstat().await
}

pub async fn r#move(
	from: impl AsUrl,
	to: impl AsUrl,
	attrs: impl Into<Attrs>,
	follow: bool,
) -> io::Result<Transit> {
	let (from, to) = (from.as_url(), to.as_url());
	let attrs = attrs.into();

	let mut rx = Engines::new(from).await?.move_to(to, attrs, follow).await?;
	if rx.is_supported().await {
		return Ok(rx);
	}

	let mut rx = Engines::new(to).await?.move_from(from, attrs, follow).await?;
	if rx.is_supported().await {
		return Ok(rx);
	}

	Ok(Mover::new(from.into(), to.into(), attrs, follow).spawn())
}

pub(crate) async fn open<U>(url: U) -> io::Result<RwFile>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.open().await
}

pub async fn prepare<U, V>(to: U, from: V, stat: Stat, force: bool) -> io::Result<UrlBuf>
where
	U: AsUrl,
	V: AsUrl,
{
	Engines::new(to.as_url()).await?.prepare(from.as_url(), stat, force).await
}

pub async fn read_dir<U>(url: U) -> io::Result<ReadDir>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.read_dir().await
}

pub async fn read_link<U>(url: U) -> io::Result<PathBufDyn>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.read_link().await
}

pub(crate) async fn revalidate(file: &File) -> io::Result<Option<File>> {
	Engines::new(file.as_url()).await?.revalidate(file.clone()).await
}

pub async fn remove_dir<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.remove_dir().await
}

pub async fn remove_dir_all<U>(url: U) -> io::Result<Removal>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.remove_dir_all().await
}

pub async fn remove_dir_clean<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.remove_dir_clean().await
}

pub async fn remove_file<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.remove_file().await
}

pub async fn rename<U, V>(from: U, to: V) -> io::Result<UrlBuf>
where
	U: AsUrl,
	V: AsUrl,
{
	let (from, to) = (from.as_url(), to.as_url());
	if from.auth().same_service(to.auth()) {
		Engines::new(from).await?.rename(to).await
	} else {
		Err(io::ErrorKind::CrossesDevices.into())
	}
}

pub async fn set_attrs<U, A>(url: U, attrs: A) -> io::Result<()>
where
	U: AsUrl,
	A: Into<Attrs>,
{
	Engines::new(url.as_url()).await?.set_attrs(attrs.into()).await
}

pub async fn stat<U>(url: U) -> io::Result<Stat>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.stat().await
}

pub async fn symlink_dir<U, S>(link: U, original: S, force: bool) -> io::Result<()>
where
	U: AsUrl,
	S: AsStrand,
{
	Engines::new(link.as_url()).await?.symlink_dir(original, force).await
}

pub async fn symlink_file<U, S>(link: U, original: S, force: bool) -> io::Result<()>
where
	U: AsUrl,
	S: AsStrand,
{
	Engines::new(link.as_url()).await?.symlink_file(original, force).await
}

pub async fn trash<U>(url: U) -> io::Result<()>
where
	U: AsUrl,
{
	Engines::new(url.as_url()).await?.trash().await
}

pub fn try_absolute<'a, U>(url: U) -> Option<UrlCow<'a>>
where
	U: Into<UrlCow<'a>>,
{
	let url = url.into();
	if url.is_regular() {
		yazi_fs::engine::local::try_absolute(url)
	} else {
		super::try_absolute_impl(url)
	}
}

pub async fn write<U, C>(url: U, contents: C) -> io::Result<()>
where
	U: AsUrl,
	C: AsRef<[u8]>,
{
	Engines::new(url.as_url()).await?.write(contents).await
}

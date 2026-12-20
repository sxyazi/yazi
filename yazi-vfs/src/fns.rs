use std::io::{self, ErrorKind};

use yazi_fs::engine::Successor;
use yazi_shared::{strand::{StrandBuf, StrandLike}, url::{AsUrl, UrlBuf, UrlLike}};
use yazi_shim::OptionExt;

use crate::engine;

pub async fn maybe_exists(url: impl AsUrl) -> bool {
	match engine::lstat(url).await {
		Ok(_) => true,
		Err(e) => e.kind() != ErrorKind::NotFound,
	}
}

pub async fn unique_dir(mut url: UrlBuf) -> io::Result<UrlBuf> {
	let mut err = match engine::create_dir(&url).await {
		Ok(()) => return Ok(url),
		Err(e) if e.kind() == ErrorKind::AlreadyExists => e,
		Err(e) => return Err(e),
	};

	let Some(name) = url.name().owned() else {
		return Err(io::Error::new(ErrorKind::InvalidInput, "empty directory name"));
	};

	let mut buf = StrandBuf::with_capacity(url.loc().kind(), name.len() + 5);
	for i in 1..=1000 {
		buf.clear();
		buf.try_push(&name)?;
		buf.push_str(format!("_{i}"));

		url.try_set_name(&buf)?;
		match engine::create_dir(&url).await {
			Ok(()) => return Ok(url),
			Err(e) if e.kind() == ErrorKind::AlreadyExists => err = e,
			Err(e) => return Err(e),
		}
	}

	Err(err)
}

pub async fn unique_file(url: UrlBuf) -> io::Result<engine::RwFile> {
	unique_file_with(url, async |u| engine::create_file_new(u).await).await.map(|(_, f)| f)
}

pub async fn unique_file_with<F, T>(mut url: UrlBuf, create: F) -> io::Result<(UrlBuf, T)>
where
	F: AsyncFn(&UrlBuf) -> io::Result<T>,
{
	let mut err = match create(&url).await {
		Ok(t) => return Ok((url, t)),
		Err(e) if e.kind() == ErrorKind::AlreadyExists => e,
		Err(e) => return Err(e),
	};

	let Some(stem) = url.stem().owned() else {
		return Err(io::Error::new(ErrorKind::InvalidInput, "empty file stem"));
	};

	let ext = url.ext().owned();
	let mut buf = StrandBuf::with_capacity(
		url.loc().kind(),
		stem.len() + ext.as_ref().map_or(0, |e| e.len()) + 6,
	);

	for i in 1..=1000 {
		buf.clear();
		buf.try_push(&stem)?;
		buf.push_str(format!("_{i}"));

		if let Some(e) = &ext {
			buf.push_str(".");
			buf.try_push(e)?;
		}

		url.try_set_name(&buf)?;
		match create(&url).await {
			Ok(t) => return Ok((url, t)),
			Err(e) if e.kind() == ErrorKind::AlreadyExists => err = e,
			Err(e) => return Err(e),
		}
	}

	Err(err)
}

/// Move each entry to the next URL, wrapping the last to the first.
/// On failure, try to undo completed moves in reverse order.
pub async fn rotate<'a>(urls: impl IntoIterator<Item = &'a UrlBuf>) -> io::Result<()> {
	let mut urls: Vec<_> = urls.into_iter().collect();
	let [_, .., last] = urls.as_slice() else { return Ok(()) };
	let tmp = Successor::sibling(last)?;

	// Walk tmp -> a -> b -> c -> tmp backwards so each destination is vacant.
	urls.insert(0, &tmp);
	urls.push(&tmp);

	for (i, &[from, to]) in urls.array_windows().enumerate().rev() {
		let Err(e) = move_to_vacant(from, to).await else { continue };

		for &[src, dst] in urls[i + 1..].array_windows() {
			if let Err(undo) = move_to_vacant(dst, src).await {
				return Err(io::Error::new(
					undo.kind(),
					format!("{e}. Failed to restore {dst} to {src}: {undo}. Temporary path: {tmp}"),
				));
			}
		}

		return Err(e);
	}
	Ok(())
}

async fn move_to_vacant(from: &UrlBuf, to: &UrlBuf) -> io::Result<UrlBuf> {
	if maybe_exists(to).await {
		return Err(io::Error::new(
			ErrorKind::AlreadyExists,
			format!("Destination already exists: {to}"),
		));
	}

	engine::rename(from, to).await
}

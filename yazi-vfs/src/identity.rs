use std::io;

use futures::{StreamExt, stream::FuturesUnordered};
use tokio::{join, try_join};
use yazi_fs::{engine::Engine, identity::Sameness};
use yazi_macro::ok_or_not_found;
use yazi_shared::url::{Url, UrlBuf, UrlLike};

pub(super) struct Identity;

impl Identity {
	pub(super) async fn same_entry<E: Engine>(a: &E, b: Url<'_>) -> io::Result<Sameness> {
		a.lstat().await?; // Ensure the source entry exists before comparing with the other

		let b = b.physical();
		if !a.as_url().auth().same_service(b.auth()) {
			return Ok(Sameness::Unknown);
		}

		let (a, b) = try_join!(Self::resolve_entry::<E>(a.as_url()), Self::resolve_entry::<E>(b))?;
		Ok(if a == b { Sameness::Same } else { Sameness::Unknown })
	}

	pub(super) async fn same_entry_any<'a, E, I>(a: &E, paths: I) -> io::Result<Sameness>
	where
		E: Engine,
		I: IntoIterator<Item = Url<'a>>,
	{
		a.lstat().await?; // Ensure the source entry exists before comparing with others

		let a = a.as_url();
		let rights: FuturesUnordered<_> = paths
			.into_iter()
			.map(Url::physical)
			.filter(|b| a.auth().same_service(b.auth()))
			.map(Self::resolve_entry::<E>)
			.collect();

		if rights.is_empty() {
			return Ok(Sameness::Unknown);
		}

		let (left, rights) = join!(Self::resolve_entry::<E>(a), rights.collect::<Vec<_>>());
		let left = left?;

		let mut not_found = None;
		for right in rights {
			let right = ok_or_not_found!(right, e => {
				not_found.get_or_insert(e);
				continue;
			});

			if left == right {
				return Ok(Sameness::Same);
			}
		}

		not_found.map_or(Ok(Sameness::Unknown), Err)
	}

	pub(super) async fn same_file<E: Engine>(a: &E, b: Url<'_>) -> io::Result<Sameness> {
		let b = b.physical();
		if !a.as_url().auth().same_service(b.auth()) {
			return Ok(Sameness::Unknown);
		}

		let b = ok_or_not_found!(E::new(b).await?.canonicalize().await, return Ok(Sameness::Unknown));
		Ok(if a.canonicalize().await? == b { Sameness::Same } else { Sameness::Unknown })
	}

	async fn resolve_entry<E: Engine>(url: Url<'_>) -> io::Result<UrlBuf> {
		let (parent, name) = url.parent().zip(url.name()).ok_or(io::ErrorKind::InvalidInput)?;
		let parent = E::new(parent).await?.canonicalize().await?;

		Ok(parent.try_join(name)?)
	}
}

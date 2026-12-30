use std::{borrow::Cow, ops::Deref};

use anyhow::{Result, anyhow, ensure};
use percent_encoding::percent_decode;
use serde::Deserialize;
use yazi_shim::bytes::BytesExt;

use crate::{auth::{Auth, AuthArc, AuthKind, Scheme, View}, domain::Domain, path::{PathCow, PathKind, PathLike}, spec::ParsedSpec, url::Url, wire::Wire};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct Spec {
	#[serde(flatten)]
	pub auth:       AuthArc,
	pub(crate) uri: usize,
	pub(crate) urn: usize,
}

impl Deref for Spec {
	type Target = Auth;

	fn deref(&self) -> &Self::Target { &self.auth }
}

impl Spec {
	pub fn parse<'a>(bytes: &'a [u8]) -> Result<(Self, PathCow<'a>)> {
		let parsed = ParsedSpec::parse(bytes)?;
		let rest = parsed.rest();

		// Decode domain and ports
		let mut skip = 0;
		let (domain, uri, urn) = match &parsed.scheme {
			Scheme::Regular => (Domain::default(), None, None),
			_ => Self::decode_param(rest, &mut skip)?,
		};

		// Resolve authority
		let auth = AuthArc::get(&parsed.scheme, &domain)?;

		// Decode path
		let (path, auth) = match auth.kind {
			AuthKind::Hub => Self::decode_hub(auth, parsed.tilde, &rest[skip..])?,
			AuthKind::View => Self::decode_view(auth, parsed.tilde, &rest[skip..])?,
			_ => (Self::decode_path(auth.path_kind()?, parsed.tilde, &rest[skip..])?, auth),
		};

		let (uri, urn) = Self::normalize_ports(auth.kind, uri, urn, &path)?;
		Ok((Self { auth, uri, urn }, path))
	}

	pub(crate) const fn ports(&self) -> (usize, usize) { (self.uri, self.urn) }

	#[inline]
	pub fn with_ports(self, uri: usize, urn: usize) -> Self { Self { uri, urn, ..self } }

	#[inline]
	pub fn zeroed(self) -> Self { self.with_ports(0, 0) }

	fn decode_param<'a>(
		bytes: &'a [u8],
		skip: &mut usize,
	) -> Result<(Domain<'a>, Option<usize>, Option<usize>)> {
		let (param, rest) = bytes.split_byte_once(b'/').unwrap_or((bytes, &[]));
		*skip += bytes.len() - rest.len();

		let (domain, uri, urn) = Self::decode_ports(param)?;
		let domain: Cow<[u8]> = percent_decode(domain).into();

		Ok((domain.into(), uri, urn))
	}

	fn decode_ports(bytes: &[u8]) -> Result<(&[u8], Option<usize>, Option<usize>)> {
		let Some((rest, a)) = bytes.rsplit_once(|&b| b == b':') else { return Ok((bytes, None, None)) };
		let a = if a.is_empty() { None } else { Some(str::from_utf8(a)?.parse()?) };

		let Some((domain, b)) = rest.rsplit_once(|&b| b == b':') else { return Ok((rest, a, None)) };
		let b = if b.is_empty() { None } else { Some(str::from_utf8(b)?.parse()?) };

		Ok((domain, b, a))
	}

	fn decode_path<'a>(kind: PathKind, tilde: bool, bytes: &'a [u8]) -> Result<PathCow<'a>> {
		let bytes: Cow<_> = if tilde { percent_decode(bytes).into() } else { bytes.into() };
		PathCow::with(kind, bytes)
	}

	fn decode_hub<'a>(
		mut auth: AuthArc,
		tilde: bool,
		bytes: &'a [u8],
	) -> Result<(PathCow<'a>, AuthArc)> {
		ensure!(bytes.first() == Some(&b'@'), "Hub URL requires an `@` parent marker");
		let (domains, path) = bytes[1..]
			.split_byte_once(b'/')
			.ok_or_else(|| anyhow!("Hub URL requires a path delimiter"))?;

		let path = Self::decode_path(PathKind::Os, tilde, path)?;
		let depth = path.components().auth_depth();
		if depth == 0 {
			ensure!(domains.is_empty(), "Hub URL has too many parent domains");
			return Ok((path, auth));
		}

		let (mut count, mut parent) = (0, None);
		for domain in domains.rsplit(|&b| b == b',') {
			count += 1;
			parent = Some(AuthArc::from(Auth {
				kind: auth.kind,
				scheme: auth.scheme.clone(),
				domain: Domain::from(Cow::from(percent_decode(domain))).into_owned(),
				parent,
				view: Default::default(),
			}));
		}

		ensure!(count == depth, "Hub URL parent depth does not match its path");
		auth.make_mut().parent = parent;
		Ok((path, auth))
	}

	fn decode_view<'a>(
		mut auth: AuthArc,
		tilde: bool,
		bytes: &'a [u8],
	) -> Result<(PathCow<'a>, AuthArc)> {
		ensure!(bytes.first() == Some(&b'@'), "View URL requires an `@` metadata marker");
		let (meta, path) = bytes[1..]
			.split_byte_once(b'/')
			.ok_or_else(|| anyhow!("View URL requires a path delimiter"))?;

		let meta: Cow<[u8]> = percent_decode(meta).into();
		let data = Wire::decode(&meta)?;

		let (Self { auth: source, .. }, path) = if tilde {
			let physical: Cow<[u8]> = percent_decode(path).into();
			Self::parse(&physical).map(|(s, p)| (s, p.into_owned().into()))?
		} else {
			Self::parse(path)?
		};

		auth.make_mut().view = View { source, data }.into();
		auth.validate()?;
		Ok((path, auth))
	}

	fn normalize_ports(
		kind: AuthKind,
		uri: Option<usize>,
		urn: Option<usize>,
		path: &PathCow,
	) -> Result<(usize, usize)> {
		Ok(match kind {
			AuthKind::Regular => {
				ensure!(uri.is_none() && urn.is_none(), "Regular scheme cannot have ports");
				(path.name().is_some() as usize, path.name().is_some() as usize)
			}
			AuthKind::View => {
				let (uri, urn) = (uri.unwrap_or(0), urn.unwrap_or(0));
				ensure!(urn <= uri, "View URN cannot be longer than URI");
				(uri, urn)
			}
			AuthKind::Mount => (uri.unwrap_or(0), urn.unwrap_or(0)),
			AuthKind::Hub | AuthKind::Scope | AuthKind::Sftp => {
				let uri = uri.unwrap_or(path.name().is_some() as usize);
				let urn = urn.unwrap_or(path.name().is_some() as usize);
				(uri, urn)
			}
		})
	}

	pub(crate) fn retrieve_ports(url: Url) -> (usize, usize) {
		match url {
			Url::Os { loc, .. } if url.is_regular() => {
				(loc.file_name().is_some() as usize, loc.file_name().is_some() as usize)
			}
			Url::Os { loc, .. } => (loc.uri().components().count(), loc.urn().components().count()),
			Url::Unix { loc, .. } => (loc.uri().components().count(), loc.urn().components().count()),
		}
	}
}

use std::{borrow::Cow, ffi::OsStr, path::Path};

use anyhow::Result;

use crate::{auth::{AuthArc, AuthKind}, path::{DynPathRef, EndsWithError, JoinError, PathDyn, StartsWithError, StripPrefixError}, spec::Spec, strand::{AsStrand, Strand}, url::{AsUrl, Components, Display, Encode, Url, UrlBuf, UrlCow}};

pub trait UrlLike
where
	Self: AsUrl,
{
	fn as_cow(&self) -> UrlCow<'_> { self.as_url().as_cow() }

	fn as_local(&self) -> Option<&Path> { self.as_url().as_local() }

	fn to_url(&self) -> UrlBuf { self.as_url().into() }

	fn auth(&self) -> &AuthArc { self.as_url().auth() }

	fn base(&self) -> Url<'_> { self.as_url().base() }

	fn components(&self) -> Components<'_> { self.as_url().into() }

	fn covariant(&self, other: impl AsUrl) -> bool { self.as_url().covariant(other) }

	fn display(&self) -> Display<'_> { Display(self.as_url()) }

	fn encode(&self) -> Encode<'_> { self.as_url().encode() }

	fn ext(&self) -> Option<Strand<'_>> { self.as_url().ext() }

	fn has_base(&self) -> bool { self.as_url().has_base() }

	fn has_root(&self) -> bool { self.as_url().has_root() }

	fn has_trail(&self) -> bool { self.as_url().has_trail() }

	fn is_absolute(&self) -> bool { self.as_url().is_absolute() }

	fn is_regular(&self) -> bool { self.as_url().is_regular() }

	fn is_rejoinable(&self) -> bool { self.as_url().is_rejoinable() }

	fn is_view(&self) -> bool { self.as_url().is_view() }

	fn key(&self) -> PathDyn<'_> { self.as_url().key() }

	fn kind(&self) -> AuthKind { self.as_url().kind() }

	fn loc(&self) -> PathDyn<'_> { self.as_url().loc() }

	fn name(&self) -> Option<Strand<'_>> { self.as_url().name() }

	fn os_str(&self) -> Cow<'_, OsStr> { self.components().os_str() }

	fn pair(&self) -> Option<(Url<'_>, PathDyn<'_>)> { self.as_url().pair() }

	fn parent(&self) -> Option<Url<'_>> { self.as_url().parent() }

	fn physical(&self) -> Url<'_> { self.as_url().physical() }

	fn spec(&self) -> Spec { self.as_url().spec() }

	fn stem(&self) -> Option<Strand<'_>> { self.as_url().stem() }

	fn trail(&self) -> Url<'_> { self.as_url().trail() }

	fn triple(&self) -> (PathDyn<'_>, PathDyn<'_>, PathDyn<'_>) { self.as_url().triple() }

	fn try_ends_with(&self, child: impl AsUrl) -> Result<bool, EndsWithError> {
		self.as_url().try_ends_with(child)
	}

	fn try_join(&self, path: impl AsStrand) -> Result<UrlBuf, JoinError> {
		self.as_url().try_join(path)
	}

	fn try_replace<'a>(&self, take: usize, to: impl DynPathRef<'a>) -> Result<UrlCow<'a>> {
		self.as_url().try_replace(take, to)
	}

	fn try_starts_with(&self, base: impl AsUrl) -> Result<bool, StartsWithError> {
		self.as_url().try_starts_with(base)
	}

	fn try_strip_prefix(&self, base: impl AsUrl) -> Result<PathDyn<'_>, StripPrefixError> {
		self.as_url().try_strip_prefix(base)
	}

	fn uri(&self) -> PathDyn<'_> { self.as_url().uri() }

	fn urn(&self) -> PathDyn<'_> { self.as_url().urn() }
}

impl UrlLike for UrlBuf {}
impl UrlLike for UrlCow<'_> {}

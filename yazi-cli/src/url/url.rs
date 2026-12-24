use std::{ffi::OsString, io::{self, Write}, iter::Peekable, str::Split};

use anyhow::{Context, Result, ensure};
use yazi_shared::{strand::{AsStrand, StrandCow, StrandLike}, url::{AsUrl, Url, UrlCow}, wire::Wire};

#[derive(clap::Args)]
pub(crate) struct CommandUrl {
	/// Comma-separated fields.
	fields: String,
	url:    OsString,
}

impl CommandUrl {
	pub(crate) fn print(self) -> Result<()> {
		let url = UrlCow::try_from(self.url.as_encoded_bytes())?;

		let mut stdout = io::stdout().lock();
		for field in self.fields.split(',') {
			let value = Self::field(url.as_url(), field)?;
			let bytes = value.encoded_bytes();
			ensure!(!bytes.contains(&0), "URL field contains NUL: {field}");
			stdout.write_all(bytes)?;
			stdout.write_all(b"\0")?;
		}

		Ok(stdout.flush()?)
	}

	fn field<'a>(url: Url<'a>, field: &str) -> Result<StrandCow<'a>> {
		let mut parts = field.split('.').peekable();
		let Some(url) = Self::resolve(url, &mut parts) else { return Ok(Default::default()) };

		match parts.next() {
			None => return Ok(url.components().strand()),
			Some("data") => return Self::data(url, parts),
			Some(name) if parts.next().is_none() => Self::attr(url, name),
			_ => None,
		}
		.with_context(|| format!("Unknown URL field: {field}"))
	}

	fn attr<'a>(url: Url<'a>, name: &str) -> Option<StrandCow<'a>> {
		let auth = url.auth();
		let boolean = |b| if b { "true" } else { "false" }.into();

		Some(match name {
			"scheme" => auth.scheme.as_strand().into(),
			"kind" => auth.kind.into(),
			"domain" => auth.domain.as_strand().into(),
			"path" => url.loc().encoded_bytes().into(),
			"name" => url.name().unwrap_or_default().into(),
			"stem" => url.stem().unwrap_or_default().into(),
			"ext" => url.ext().unwrap_or_default().into(),
			"key" => url.key().encoded_bytes().into(),
			"uri" => url.uri().encoded_bytes().into(),
			"urn" => url.urn().encoded_bytes().into(),
			"is_local" => boolean(auth.is_local()),
			"is_regular" => boolean(url.is_regular()),
			"is_view" => boolean(url.is_view()),
			"is_absolute" => boolean(url.is_absolute()),
			"has_root" => boolean(url.has_root()),
			_ => return None,
		})
	}

	fn data<'a, I>(url: Url<'a>, mut parts: I) -> Result<StrandCow<'static>>
	where
		I: Iterator<Item = &'a str>,
	{
		let value = url.auth().view.data().and_then(|v| parts.try_fold(v, Wire::get));
		let Some(value) = value else { return Ok(Default::default()) };

		let mut buf = String::new();
		value.encode(&mut buf)?;
		Ok(buf.into())
	}

	fn resolve<'a>(mut url: Url<'a>, parts: &mut Peekable<Split<'_, char>>) -> Option<Url<'a>> {
		while let Some(&name) = parts.peek() {
			url = match name {
				"base" => url.base(),
				"physical" => url.physical(),
				"trail" => url.trail(),
				"parent" => url.parent()?,
				_ => break,
			};
			parts.next();
		}
		Some(url)
	}
}

use std::slice;

use mlua::{BorrowedBytes, ExternalError, FromLuaMulti, IntoLua, Lua, LuaString, MultiValue, Value};
use ratatui_core::text::Span as TextSpan;
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use super::{Line, Span};

#[derive(Clone, Copy)]
pub enum Truncate {
	Start(usize),
	Middle(usize),
	End(usize),
}

impl Truncate {
	pub fn compose(lua: &Lua) -> mlua::Result<Value> {
		let f = lua.create_function(|lua, (mut value, mode): (Value, Self)| {
			let remaining = match &mut value {
				Value::String(s) => mode.string(lua, s)?,
				Value::UserData(ud) => match ud.borrow_mut::<Span>() {
					Ok(mut span) => mode.span(&mut span),
					Err(mlua::Error::UserDataTypeMismatch) => mode.line(&mut ud.borrow_mut::<Line>()?.spans),
					Err(e) => return Err(e),
				},
				_ => Err("expected a string, Line, or Span".into_lua_err())?,
			};
			Ok((value, remaining))
		})?;

		f.into_lua(lua)
	}

	fn string(self, lua: &Lua, s: &mut LuaString) -> mlua::Result<usize> {
		let max = self.max();

		if max == 0 {
			*s = lua.create_string("")?;
			return Ok(0);
		}

		let bytes = s.as_bytes();
		if bytes.len() <= max && bytes.is_ascii() {
			return Ok(max - bytes.len());
		}

		let text = String::from_utf8_lossy(&bytes);
		match self.cut(&[TextSpan::raw(&*text)]) {
			Cut::Fits(rest) => return Ok(rest),
			Cut::Replace((_, a), (_, b)) => {
				*s = lua.create_string([&text[..a], "…", &text[b..]].concat())?;
			}
		}
		Ok(0)
	}

	fn span(self, span: &mut TextSpan) -> usize {
		if self.max() == 0 {
			span.content = "".into();
			return 0;
		}

		match self.cut(slice::from_ref(span)) {
			Cut::Fits(rest) => return rest,
			Cut::Replace((_, a), (_, b)) => span.content.to_mut().replace_range(a..b, "…"),
		}
		0
	}

	fn line(self, spans: &mut Vec<TextSpan>) -> usize {
		if self.max() == 0 {
			spans.clear();
			return 0;
		}

		match self.cut(spans) {
			Cut::Fits(rest) => return rest,
			Cut::Replace((x, a), (y, b)) if x == y => spans[x].content.to_mut().replace_range(a..b, "…"),
			Cut::Replace((x, a), (y, b)) => {
				spans[x].content.to_mut().truncate(a);
				spans[y].content.to_mut().drain(..b);
				spans.splice(x + 1..y, [TextSpan::raw("…")]);
			}
		}
		0
	}

	fn cut(self, spans: &[TextSpan]) -> Cut {
		let max = self.max();
		let head = self.head();

		// Cut a single ASCII span by byte offset to avoid walking its graphemes.
		if let [span] = spans
			&& span.content.len() > max
			&& span.content.is_ascii()
		{
			let tail = max - 1 - head;
			return Cut::Replace((0, head), (0, span.content.len() - tail));
		}

		// Check whether the text fits so we can leave it unchanged.
		if let Some(rest) = spans.iter().try_fold(max, |rest, span| {
			let s = &span.content;
			if s.len() > rest.saturating_mul(4) {
				None
			} else if s.is_ascii() {
				rest.checked_sub(s.len())
			} else {
				rest.checked_sub(s.width())
			}
		}) {
			return Cut::Fits(rest);
		}

		// Scan inward from both ends to find grapheme boundaries.
		let mut it = spans.iter().enumerate().flat_map(|(i, a)| {
			a.content.grapheme_indices(true).map(move |(j, b)| (i, j, b.len(), b.width()))
		});

		// Pick what to keep on the left so we know how much room is left for the right.
		let mut acc = 0;
		let Some((x, a, len, width)) = it.find(|&(_, _, _, n)| Self::exceeds(&mut acc, n, head)) else {
			return Cut::Fits(max - acc);
		};

		let limit = self.limit(acc);
		let last = it.rfind(|&(_, _, _, n)| Self::exceeds(&mut acc, n, limit));
		if let Some((y, b, len_, _)) = last {
			let more = if self.one_more_left(acc, width) { len } else { 0 };
			Cut::Replace((x, a + more), (y, b + len_))
		} else if acc + width <= max {
			Cut::Fits(max - acc - width)
		} else {
			// The right scan counted every remaining character, so replace only the one
			// that stopped the left scan with an "…".
			Cut::Replace((x, a), (x, a + len))
		}
	}

	fn max(self) -> usize {
		match self {
			Self::Start(max) | Self::Middle(max) | Self::End(max) => max,
		}
	}

	fn head(self) -> usize {
		match self {
			Self::Start(_) => 0,
			Self::Middle(max) => max / 2,
			Self::End(max) => max - 1,
		}
	}

	fn limit(self, acc: usize) -> usize {
		match self {
			// Leave 1 column for "…" and use the rest for the right side.
			// With "ABCDEFGHIJK" and 8 columns, keep the last 7 letters: "…EFGHIJK".
			Self::Start(max) => max - 1,

			// Leave 1 column for "…" and share the rest between both sides.
			// With "ABCDEFGHIJK" and 8 columns, keep 4 on the left and 3 on the right: "ABCD…IJK".
			Self::Middle(max) => max - 1,

			// Keep only what already fit on the left. Add nothing from the right.
			// With "ABCDEFGHIJK" and 8 columns, keep the first 7 letters and end with "…": "ABCDEFG…".
			Self::End(_) => acc,
		}
	}

	// In middle mode, let the left side use any space the right side leaves.
	// With "ABCDE界FG" and 8 columns, "ABCD…FG" leaves 1 column free.
	// "界" needs 2 columns, but "E" fits, so keep it: "ABCDE…FG".
	fn one_more_left(self, acc: usize, width: usize) -> bool {
		matches!(self, Self::Middle(max) if acc + width < max)
	}

	fn exceeds(width: &mut usize, n: usize, limit: usize) -> bool {
		if *width + n > limit {
			return true;
		}

		*width += n;
		false
	}
}

impl FromLuaMulti for Truncate {
	fn from_lua_multi(values: MultiValue, lua: &Lua) -> mlua::Result<Self> {
		if let Some(Value::Table(opts)) = values.front() {
			let max = opts.raw_get("max")?;
			let rtl: bool = opts.raw_get("rtl")?;

			crate::deprecate!(
				lua,
				"`ui.truncate(text, opts)` has been deprecated, use `ui.truncate(text, max, mode)` instead in your {}. Use \"start\" for `rtl = true` and \"end\" otherwise."
			);
			return Ok(if rtl { Self::Start(max) } else { Self::End(max) });
		}

		let (max, mode) = <(usize, Option<BorrowedBytes>)>::from_lua_multi(values, lua)?;

		Ok(match mode.as_deref() {
			None | Some(b"end") => Self::End(max),
			Some(b"start") => Self::Start(max),
			Some(b"middle") => Self::Middle(max),
			_ => Err("expected start, middle, or end".into_lua_err())?,
		})
	}
}

// --- Cut
enum Cut {
	Fits(usize),
	Replace((usize, usize), (usize, usize)),
}

#[cfg(test)]
mod tests {
	use mlua::{UserDataRef, chunk};

	use super::*;

	fn truncate(s: &str, max: usize, rtl: bool) -> String {
		let lua = Lua::new();
		let comp = Line::compose(&lua).unwrap();
		let f = Truncate::compose(&lua).unwrap();
		let line: UserDataRef<Line> = lua
			.load(chunk! {
				return $f($comp($s), $max, $rtl and "start" or "end")
			})
			.call(())
			.unwrap();

		line.spans.iter().map(|s| &*s.content).collect()
	}

	#[test]
	fn test_truncate() {
		assert_eq!(truncate("你好，world", 0, false), "");
		assert_eq!(truncate("你好，world", 1, false), "…");
		assert_eq!(truncate("你好，world", 2, false), "…");

		assert_eq!(truncate("你好，世界", 3, false), "你…");
		assert_eq!(truncate("你好，世界", 4, false), "你…");
		assert_eq!(truncate("你好，世界", 5, false), "你好…");

		assert_eq!(truncate("Hello, world", 5, false), "Hell…");
		assert_eq!(truncate("Ni好，世界", 3, false), "Ni…");
	}

	#[test]
	fn test_truncate_rtl() {
		assert_eq!(truncate("world，你好", 0, true), "");
		assert_eq!(truncate("world，你好", 1, true), "…");
		assert_eq!(truncate("world，你好", 2, true), "…");

		assert_eq!(truncate("你好，世界", 3, true), "…界");
		assert_eq!(truncate("你好，世界", 4, true), "…界");
		assert_eq!(truncate("你好，世界", 5, true), "…世界");

		assert_eq!(truncate("Hello, world", 5, true), "…orld");
		assert_eq!(truncate("你好，Shi界", 3, true), "…界");
	}

	#[test]
	fn test_truncate_oboe() {
		assert_eq!(truncate("Hello, world", 11, false), "Hello, wor…");
		assert_eq!(truncate("你好，世界", 9, false), "你好，世…");
		assert_eq!(truncate("你好，世Jie", 9, false), "你好，世…");

		assert_eq!(truncate("Hello, world", 11, true), "…llo, world");
		assert_eq!(truncate("你好，世界", 9, true), "…好，世界");
		assert_eq!(truncate("Ni好，世界", 9, true), "…好，世界");
	}

	#[test]
	fn test_truncate_exact() {
		assert_eq!(truncate("Hello, world", 12, false), "Hello, world");
		assert_eq!(truncate("你好，世界", 10, false), "你好，世界");

		assert_eq!(truncate("Hello, world", 12, true), "Hello, world");
		assert_eq!(truncate("你好，世界", 10, true), "你好，世界");
	}

	#[test]
	fn test_truncate_overflow() {
		assert_eq!(truncate("Hello, world", 13, false), "Hello, world");
		assert_eq!(truncate("你好，世界", 11, false), "你好，世界");

		assert_eq!(truncate("Hello, world", 13, true), "Hello, world");
		assert_eq!(truncate("你好，世界", 11, true), "你好，世界");
	}
}

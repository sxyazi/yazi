use anyhow::Result;
use mlua::{ErrorContext, ExternalError, IntoLua};
use yazi_binding::runtime_scope;
use yazi_core::Ctx;
use yazi_dds::{Pubsub, Subscription};
use yazi_parser::spark::{Spark, SparkKind};
use yazi_plugin::LUA;

use crate::{Actor, lives::Lives};

pub struct Preflight;

impl Preflight {
	pub fn act<'a, A: Actor>(
		cx: &mut Ctx,
		form: A::Form,
		spark: fn(A::Form) -> Spark<'a>,
	) -> Result<A::Form>
	where
		A::Form: TryFrom<Spark<'a>, Error = ()>,
	{
		let Some(kind) = A::hook(cx, &form) else { return Ok(form) };

		let subscriptions = Pubsub::subscriptions(kind.into(), false);
		if subscriptions.is_empty() {
			return Ok(form);
		}

		let result = Self::dispatch(cx, kind, spark(form), subscriptions)?;
		Ok(result.try_into().unwrap())
	}

	fn dispatch<'a>(
		cx: &mut Ctx,
		kind: SparkKind,
		spark: Spark<'a>,
		subscriptions: Vec<Subscription>,
	) -> mlua::Result<Spark<'a>> {
		Lives::scope(cx, |cx| {
			let mut body = spark.into_lua(&LUA)?;

			for Subscription { plugin, callback, .. } in subscriptions {
				body = runtime_scope!(cx, &plugin, callback.call(body)).map_err(|e| {
					format!("Failed to run `{kind}` event handler in `{plugin}` plugin: {e}").into_lua_err()
				})?;

				if body.is_nil() {
					return Err(
						format!("`{kind}` event cancelled by `{plugin}` plugin on preflight").into_lua_err(),
					);
				}
			}

			Spark::from_lua(&LUA, kind, body)
				.with_context(|e| format!("Unexpected return type from `{kind}` event handlers: {e}"))
		})
	}
}

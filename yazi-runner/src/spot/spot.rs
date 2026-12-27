use mlua::{ExternalError, ObjectLike};
use tokio::select;

use crate::{Runner, loader::LOADER, spot::{SpotError, SpotJob}};

impl Runner {
	pub async fn spot(job: SpotJob) -> Result<(), SpotError> {
		tokio::task::spawn_blocking(move || {
			let scope = job.scope.clone();

			Self::block_on(async {
				select! {
					biased;
					_ = scope.cancelled() => Err(SpotError::Cancelled),
					r = Self::spot_do(job) => r.map_err(|e| {
						e.downcast_ref::<SpotError>().cloned().unwrap_or_else(|| e.into())
					}),
				}
			})
		})
		.await
		.unwrap_or(Err(SpotError::Cancelled))
	}

	async fn spot_do(job: SpotJob) -> mlua::Result<()> {
		LOADER.ensure(&job.spotter.name, |_| ()).await?;

		let lua = Self::spawn(&job)?;

		job.scope.set_hook(&lua, || SpotError::Cancelled.into_lua_err())?;

		let plugin = LOADER.load(&lua, &job.spotter.name).await?;
		if job.scope.is_cancelled() { Ok(()) } else { plugin.call_async_method("spot", job).await }
	}
}

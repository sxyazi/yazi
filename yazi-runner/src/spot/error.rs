use strum::EnumIs;
use thiserror::Error;

#[derive(Clone, Debug, EnumIs, Error)]
pub enum SpotError {
	#[error("Spot task cancelled")]
	Cancelled,
	#[error("Lua error during spot: {0}")]
	Lua(#[from] mlua::Error),
}

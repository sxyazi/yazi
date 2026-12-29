use anyhow::Result;

use crate::desktop::CommandDesktop;

impl CommandDesktop {
	pub(crate) async fn run(self) -> Result<()> {
		anyhow::bail!("Default file manager integration is unavailable on this platform")
	}
}

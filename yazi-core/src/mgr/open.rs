use yazi_boot::BOOT;
use yazi_fs::files::Files;
use yazi_macro::impl_data_any;
use yazi_shared::{event::{ActionCow, FromAction}, url::UrlBuf};

// --- OpenOpt
#[derive(Clone, Debug)]
pub struct OpenOpt {
	pub cwd:         Option<UrlBuf>,
	pub targets:     Vec<UrlBuf>,
	pub interactive: bool,
	pub hovered:     bool,
}

impl_data_any!(OpenOpt);

impl<C> FromAction<C> for OpenOpt {
	fn from_action(mut a: ActionCow, _: &C) -> anyhow::Result<Self> {
		Ok(Self {
			cwd:         a.take("cwd").ok(),
			targets:     a.take_seq(),
			interactive: a.bool("interactive"),
			hovered:     a.bool("hovered"),
		})
	}
}

impl OpenOpt {
	pub fn should_choose(&self) -> bool { !self.interactive && !BOOT.chooser_file.is_empty() }
}

// --- OpenDoOpt
#[derive(Clone, Debug, Default)]
pub struct OpenDoOpt {
	pub cwd:         UrlBuf,
	pub targets:     Files,
	pub interactive: bool,
}

impl_data_any!(OpenDoOpt);

use serde::{Deserialize, Serialize};
use strum::{EnumIs, EnumString, VariantNames};
use yazi_codegen::{DeserializeOver, DeserializeOver2};

#[derive(Deserialize, DeserializeOver, DeserializeOver2, Serialize)]
pub struct Desktop {
	pub terminal: DesktopTerminal,
}

#[derive(Clone, Copy, Deserialize, EnumIs, EnumString, VariantNames, Serialize)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum DesktopTerminal {
	#[serde(rename = "")]
	#[strum(serialize = "", disabled)]
	Unconfigured,
	Kitty,
	Foot,
	WezTerm,
	GnomeTerminal,
	Konsole,
	Ghostty,
	Alacritty,
	WindowsTerminal,
}

use serde::{Deserialize, Serialize};
use strum::{EnumIs, EnumIter, EnumString, IntoStaticStr};
use yazi_codegen::{DeserializeOver, DeserializeOver2};

#[derive(Deserialize, DeserializeOver, DeserializeOver2, Serialize)]
pub struct Desktop {
	pub terminal: DesktopTerminal,
}

#[derive(Clone, Copy, Deserialize, EnumIs, EnumIter, EnumString, IntoStaticStr, Serialize)]
#[serde(rename_all = "kebab-case")]
#[strum(serialize_all = "kebab-case")]
pub enum DesktopTerminal {
	#[serde(rename = "")]
	#[strum(disabled)]
	Unconfigured,
	Alacritty,
	Contour,
	Foot,
	Footclient,
	Ghostty,
	GnomeTerminal,
	Kitty,
	Konsole,
	Lxterminal,
	Rio,
	WezTerm,
	WindowsTerminal,
	Xterm,
}

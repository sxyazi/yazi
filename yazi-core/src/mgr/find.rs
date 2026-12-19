use serde::Deserialize;
use yazi_fs::FilterCase;
use yazi_macro::impl_data_any;
use yazi_shim::SStr;

#[derive(Clone, Debug, Deserialize)]
pub struct FindOpt {
	#[serde(default, rename = "0")]
	pub query:       SStr,
	#[serde(default)]
	pub previous:    bool,
	#[serde(flatten)]
	pub case:        FilterCase,
	#[serde(default)]
	pub interactive: bool,
}

impl_data_any!(FindOpt);

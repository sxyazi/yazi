use yazi_binding::elements::Rect;
use yazi_macro::impl_data_any;
use yazi_shared::id::Id;
use yazi_widgets::Renderable;

#[derive(Clone, Debug)]
pub struct PreviewLock {
	pub url:  Id,
	pub area: Rect,
	pub data: Vec<Renderable>,
}

impl_data_any!(PreviewLock);

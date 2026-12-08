use ratatui_core::layout::{Constraint, Layout, Rect};
use tokio::task::JoinHandle;

use super::{Message, NOTIFY_SPACING};

#[derive(Default)]
pub struct Notify {
	pub ticker:   Option<JoinHandle<()>>,
	pub messages: Vec<Message>,
}

impl Notify {
	pub fn available(area: Rect) -> Rect {
		let chunks = Layout::horizontal([Constraint::Fill(1), Constraint::Min(80)]).split(area);
		let chunks = Layout::vertical([Constraint::Fill(1), Constraint::Max(1)]).split(chunks[1]);
		chunks[0]
	}

	pub fn limit(&self, area: Rect) -> usize {
		if self.messages.is_empty() {
			return 0;
		}

		let mut height = area.height as usize;
		self
			.messages
			.iter()
			.take(3)
			.take_while(|m| {
				let cost = m.height(area.width) + NOTIFY_SPACING as usize;
				let Some(remaining) = height.checked_sub(cost) else { return false };

				height = remaining;
				true
			})
			.count()
			.max(1)
	}
}

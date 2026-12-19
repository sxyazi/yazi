use hashbrown::HashMap;
use yazi_dds::{Pubsub, ember::EmberInputs};
use yazi_macro::log_if_err;

#[derive(Debug, Default)]
pub struct InputHistories {
	inner: HashMap<String, Vec<String>>,
}

impl From<EmberInputs<'_>> for InputHistories {
	fn from(inputs: EmberInputs<'_>) -> Self { Self { inner: inputs.into() } }
}

impl InputHistories {
	pub fn get(&self, group: &str) -> &[String] {
		self.inner.get(group).map(Vec::as_slice).unwrap_or(&[])
	}

	pub fn remember(&mut self, group: &str, value: &str) {
		if group.is_empty() || value.is_empty() {
			return;
		}

		let entries = self.inner.entry_ref(group).or_default();
		if entries.last().is_some_and(|last| last == value) {
			return;
		}

		entries.retain(|entry| entry != value);
		entries.push(value.to_owned());
		if entries.len() > 20 {
			entries.drain(..entries.len() - 20);
		}

		log_if_err!(Pubsub::pub_after_inputs(&self.inner));
	}
}

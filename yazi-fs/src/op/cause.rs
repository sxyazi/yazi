#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FilesCause {
	#[default]
	None,

	Full,
	Part,
	Size,
	Rank,
	Fail,

	Create,
	Delete,
	Update,
	Upsert,

	Sort,
	Reveal,
	Conceal {
		prework: bool,
	},
}

impl FilesCause {
	pub(crate) fn conceal(self, pending: bool) -> Self {
		Self::Conceal { prework: pending && self.affects_prework() }
	}

	pub fn affects_prework(self) -> bool {
		matches!(
			self,
			Self::Full
				| Self::Part
				| Self::Create
				| Self::Update
				| Self::Upsert
				| Self::Sort
				| Self::Reveal
				| Self::Conceal { prework: true }
		)
	}
}

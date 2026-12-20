use std::{fmt, ops::Range};

use anyhow::Result;
use hashbrown::HashMap;
use yazi_shared::{path::PathDyn, strand::{AsStrand, Strand}, url::{UrlBuf, UrlCow, UrlLike}};

pub struct RenamePlan<'a> {
	pub pairs:  &'a [RenamePair<'a>],
	olds:       HashMap<Strand<'a>, usize>,
	dependents: Vec<usize>,
	pub order:  Vec<usize>,
	cycles:     Vec<Range<usize>>,
}

impl<'a> RenamePlan<'a> {
	pub fn new(pairs: &'a [RenamePair<'a>]) -> Self {
		let mut plan = Self {
			pairs,
			olds: HashMap::new(),
			dependents: vec![0; pairs.len()],
			order: Vec::new(),
			cycles: Vec::new(),
		};

		plan.collect_olds();
		plan.count_dependents();
		plan.plan_linear();
		plan.append_cycles();
		plan
	}

	pub fn iter(&self) -> impl Iterator<Item = &RenamePair<'a>> {
		self.order.iter().map(move |&i| &self.pairs[i])
	}

	pub fn linear(&self) -> &[usize] {
		&self.order[..self.cycles.first().map_or(self.order.len(), |r| r.start)]
	}

	pub fn cycles(&self) -> impl Iterator<Item = &[usize]> {
		self.cycles.iter().map(|r| &self.order[r.clone()])
	}

	// Index the old names that will change.
	fn collect_olds(&mut self) {
		self.olds = self
			.pairs
			.iter()
			.enumerate()
			.filter(|(_, pair)| pair.old != pair.new)
			.map(|(i, pair)| (pair.old, i))
			.collect();
	}

	// Count how many times each old name is used as a new name.
	fn count_dependents(&mut self) {
		for &i in self.olds.values() {
			let Some(i) = self.depends_on(i) else { continue };
			self.dependents[i] += 1;
		}
	}

	// Order renames outside cycles so each name is freed before another rename needs it.
	//
	// Given:
	//   `a -> b`, `c -> d`, `b -> c`
	// The plan follows the dependencies and records:
	//   `a -> b`, `b -> c`, `c -> d`
	// It then reverses that order for execution:
	//   `c -> d`, `b -> c`, `a -> b`
	//
	fn plan_linear(&mut self) {
		self.order = self.olds.values().copied().filter(|&i| self.dependents[i] == 0).collect();

		let mut start = 0;
		while start < self.order.len() {
			// A batch can arrive out of order. Sort its indices from largest to smallest
			// so the final reversal puts them back in the order of the original list.
			self.order[start..].sort_unstable_by(|a, b| b.cmp(a));

			let end = self.order.len();
			for j in start..end {
				let Some(i) = self.depends_on(self.order[j]) else { continue };
				self.dependents[i] -= 1;
				if self.dependents[i] == 0 {
					self.order.push(i);
				}
			}

			start = end;
		}

		self.order.reverse();
	}

	// Group the remaining renames that need to be handled together.
	//
	// Given:
	//   `a -> b`, `c -> d`, `b -> a`, `d -> c`
	// Start at `a -> b`, then follow `b -> a` back to `a` to close the first group.
	// Start at `c -> d`, then follow `d -> c` back to `c` to close the second group.
	// The plan keeps these as two separate groups:
	//   [`a -> b`, `b -> a`] and [`c -> d`, `d -> c`]
	//
	fn append_cycles(&mut self) {
		for mut i in 0..self.dependents.len() {
			if self.order.len() == self.olds.len() {
				break; // All rename indices are already in `order`.
			}

			let start = self.order.len();
			while self.dependents[i] > 0 {
				self.order.push(i);
				self.dependents[i] = 0;
				i = self.depends_on(i).unwrap();
			}
			if start < self.order.len() {
				self.cycles.push(start..self.order.len());
			}
		}
	}

	// Find the index of the rename whose old name matches this new name, if any.
	// If index 0 is `a -> b` and index 1 is `b -> c`, passing 0 returns Some(1).
	fn depends_on(&self, i: usize) -> Option<usize> {
		let new = self.pairs[i].new;
		self.olds.get(&new.as_strand()).copied()
	}
}

// --- RenamePair
pub struct RenamePair<'a> {
	pub old: Strand<'a>,
	pub new: &'a str,
}

impl<'a, T> From<(&'a T, &'a str)> for RenamePair<'a>
where
	T: AsStrand + ?Sized,
{
	fn from((old, new): (&'a T, &'a str)) -> Self { Self { old: old.as_strand(), new } }
}

impl fmt::Display for RenamePair<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{} -> {}", self.old.display(), self.new)
	}
}

impl<'a> RenamePair<'a> {
	pub fn target_url(&self, old: &UrlBuf, root_depth: usize) -> Result<UrlCow<'a>> {
		old.try_replace(root_depth, PathDyn::with_str(old.loc().kind(), self.new))
	}
}

// --- Tests
#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn test_sort() {
		fn cmp(input: &[(&str, &str)], expected: &[(&str, &str)]) {
			let renames: Vec<_> = input.iter().copied().map(RenamePair::from).collect();
			let plan = RenamePlan::new(&renames);
			let sorted: Vec<_> = plan.order.iter().map(|&i| input[i]).collect();
			assert_eq!(sorted, expected);
		}

		#[rustfmt::skip]
		cmp(
			&[("2", "3"), ("1", "2"), ("3", "4")],
			&[("3", "4"), ("2", "3"), ("1", "2")]
		);

		#[rustfmt::skip]
		cmp(
			&[("1", "3"), ("2", "3"), ("3", "4")],
			&[("3", "4"), ("1", "3"), ("2", "3")]
		);

		#[rustfmt::skip]
		cmp(
			&[("2", "1"), ("1", "2")],
			&[("2", "1"), ("1", "2")]
		);

		#[rustfmt::skip]
		cmp(
			&[("3", "2"), ("2", "1"), ("1", "3"), ("a", "b"), ("b", "c")],
			&[("b", "c"), ("a", "b"), ("3", "2"), ("2", "1"), ("1", "3")]
		);

		#[rustfmt::skip]
		cmp(
			&[("b", "b_"), ("a", "a_"), ("c", "c_")],
			&[("b", "b_"), ("a", "a_"), ("c", "c_")],
		);
	}
}

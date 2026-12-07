use hashbrown::{HashMap, HashSet};
use yazi_fs::{file::File, op::FilesOp};
use yazi_shared::{path::PathBufDyn, url::UrlBuf};

#[derive(Default)]
pub struct Patch {
	pub(super) upserts: HashMap<PathBufDyn, File>,
	pub(super) deletes: HashSet<PathBufDyn>,
}

impl Patch {
	pub(crate) fn emit(self, dir: UrlBuf) {
		match (self.deletes.is_empty(), self.upserts.is_empty()) {
			(true, true) => {}
			(false, true) => FilesOp::Delete(dir, self.deletes).emit(),
			(true, false) => FilesOp::Upsert(dir, self.upserts).emit(),
			(false, false) => {
				FilesOp::Delete(dir.clone(), self.deletes).emit();
				FilesOp::Upsert(dir, self.upserts).emit();
			}
		}
	}
}

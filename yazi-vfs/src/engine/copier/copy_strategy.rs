use std::io;

use crate::engine::RwFile;

pub(crate) const PER_CHUNK: u64 = 8 * 1024 * 1024;

pub(crate) trait CopyStrategy {
	fn copy(
		&self,
		src: &mut RwFile,
		dst: &mut RwFile,
		len: u64,
	) -> impl Future<Output = io::Result<()>> + Send;
}

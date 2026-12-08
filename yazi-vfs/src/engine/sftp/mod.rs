use std::time::Duration;

yazi_macro::mod_flat!(conn demand hardlink read_dir rename rw_file sftp stat symlinker);

pub(super) fn init() {
	tokio::spawn(async {
		loop {
			tokio::time::sleep(Duration::from_mins(1)).await;

			CONN.lock().retain(|_, pool| {
				pool.retain(|_, metrics| metrics.last_used() < Duration::from_mins(5));

				let status = pool.status();
				status.size > 0 || status.waiting > 0
			});
		}
	});
}

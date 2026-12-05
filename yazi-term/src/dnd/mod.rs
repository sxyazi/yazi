yazi_macro::mod_flat!(drop_batch drop_buffer drop_receiver drop_state);

const DROP_BATCH: usize = 5 * 1024 * 1024; // 5 MiB

static DROP_STATE: parking_lot::Mutex<Option<DropState>> = parking_lot::Mutex::new(None);

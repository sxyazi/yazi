yazi_macro::mod_pub!(copier lua sftp);

yazi_macro::mod_flat!(absolute calculator dir_entry demand engine engines file_cursor mover prepare read_dir resolver rw_file successor);

pub(super) fn init() { sftp::init(); }

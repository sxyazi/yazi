extern crate self as yazi_fs;

yazi_macro::mod_pub!(stat casefold copier remover file files mounts mover path engine identity scanner trash op splatter symlinker sorter);

yazi_macro::mod_flat!(auth cwd entries filter fns hash normalizer rename_plan stage url visibility xdg);

pub fn init() {
	CWD.init(<_>::default());

	Xdg::load();
}

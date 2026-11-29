yazi_macro::mod_flat!(identity sameness);

#[cfg(unix)]
yazi_macro::mod_flat!(unix);

#[cfg(windows)]
yazi_macro::mod_flat!(windows);

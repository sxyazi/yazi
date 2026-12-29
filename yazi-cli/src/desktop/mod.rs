yazi_macro::mod_flat!(desktop);

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
yazi_macro::mod_flat!(terminal launcher);

#[cfg(target_os = "linux")]
yazi_macro::mod_pub!(linux);

#[cfg(target_os = "macos")]
yazi_macro::mod_pub!(macos);

#[cfg(windows)]
yazi_macro::mod_pub!(windows);

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
yazi_macro::mod_pub!(unsupported);

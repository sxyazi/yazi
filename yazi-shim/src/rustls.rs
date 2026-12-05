use anyhow::anyhow;

#[expect(deprecated, reason = "Keep the existing ring TLS backend")]
pub(super) fn init() -> anyhow::Result<()> {
	::rustls::crypto::ring::default_provider()
		.install_default()
		.map_err(|_| anyhow!("Failed to install ring crypto provider"))
}

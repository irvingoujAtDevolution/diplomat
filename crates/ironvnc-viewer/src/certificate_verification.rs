pub(super) mod danger {
    use std::sync::Arc;

    use ironvnc_cfg::danger::NoCertificateVerification;
    use tokio_rustls::rustls::ClientConfig;

    pub(crate) fn create_insecure_config() -> ClientConfig {
        let mut config = ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoCertificateVerification))
            .with_no_client_auth();

        // This adds support for the SSLKEYLOGFILE env variable.
        //
        // Source: https://wiki.wireshark.org/TLS#using-the-pre-master-secret
        config.key_log = Arc::new(tokio_rustls::rustls::KeyLogFile::new());

        config
    }
}

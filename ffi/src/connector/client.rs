#[diplomat::bridge]
pub mod ffi {

    use ironvnc::connector::Sequence as _;
    use ironvnc::core::{Decode as _, Encode as _, Secret, VncSlice};
    use ironvnc::realvnc_impl::Ra2Context;
    use ironvnc::realvnc_pdu::rsa_aes::RsaAesMessage;
    use ironvnc_cfg::{
        ArdSessionSelectingClientInitCreator, ArdSessionSelection, ArdSessionTarget, DsmSecuritySelector,
        IronClientInitCreator, IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
    };
    use rand::SeedableRng as _;
    use rand::rngs::{ChaCha20Rng, SysRng};

    use crate::connector::connector_state::ffi::ClientConnectorState;
    use crate::connector::ffi::NextFrameInfo;
    use crate::consume;
    use crate::core::security::ffi::SecurityType;
    use crate::core::write_buf::ffi::WriteBuf;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};

    // Owns the whole RFB connect state machine — free when the handshake ends.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct ClientConnector(pub ironvnc::connector::ClientConnector);

    pub enum ArdSessionSelectionTarget {
        Console,
        VirtualDisplay,
    }

    impl ClientConnector {
        pub fn new(
            auth_identity: &mut GenericAuthIdentity,
            security_selector: &mut SecuritySelector,
        ) -> Result<Box<ClientConnector>, Box<IronVncError>> {
            let security_selector = consume!(security_selector);
            let auth_identity = consume!(auth_identity);

            Ok(Box::new(Self(ironvnc::connector::ClientConnector::new(
                auth_identity,
                security_selector,
                Box::new(IronClientInitCreator),
                Box::new(IronServerInitDecoderProvider),
                Box::new(IronSecurityResultDecoderProvider),
            ))))
        }

        /// Creates a connector that explicitly requests an ARD console or virtual-display session.
        pub fn new_with_ard_session_selection(
            auth_identity: &mut GenericAuthIdentity,
            security_selector: &mut SecuritySelector,
            target: ArdSessionSelectionTarget,
        ) -> Result<Box<ClientConnector>, Box<IronVncError>> {
            let security_selector = consume!(security_selector);
            let auth_identity = consume!(auth_identity);
            let target = match target {
                ArdSessionSelectionTarget::Console => ArdSessionTarget::Console,
                ArdSessionSelectionTarget::VirtualDisplay => ArdSessionTarget::VirtualDisplay,
            };

            Ok(Box::new(Self(ironvnc::connector::ClientConnector::new(
                auth_identity,
                security_selector,
                Box::new(ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(
                    target,
                ))),
                Box::new(IronServerInitDecoderProvider),
                Box::new(IronSecurityResultDecoderProvider),
            ))))
        }

        #[diplomat::attr(auto, getter = "state")]
        pub fn get_state<'a>(&'a self) -> Box<ClientConnectorState<'a>> {
            Box::new(ClientConnectorState(&self.0.state))
        }

        pub fn next_frame_info(&self) -> Option<Box<NextFrameInfo>> {
            self.0.next_frame_info().map(NextFrameInfo).map(Box::new)
        }

        /// Sends an RDP PCB v2 before the RFB version handshake. This must be called before the
        /// first connector step.
        pub fn set_preconnection_blob(
            &mut self,
            preconnection_id: u32,
            preconnection_blob: &str,
        ) -> Result<(), Box<IronVncError>> {
            self.0
                .set_preconnection_blob(ironvnc::connector::PreconnectionBlob::new(
                    preconnection_id,
                    preconnection_blob.into(),
                ))?;
            Ok(())
        }

        pub fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> Result<usize, Box<IronVncError>> {
            Ok(self.0.step(input, &mut output.0)?)
        }

        pub fn step_no_input(&mut self, output: &mut WriteBuf) -> Result<usize, Box<IronVncError>> {
            Ok(self.0.step_no_input(&mut output.0)?)
        }

        pub fn mark_transport_as_upgraded(&mut self) {
            self.0.mark_transport_as_upgraded();
        }

        /// Returns the negotiated security type, if the connector is in a state that has one
        /// (notably the `TransportUpgrade` state). `None` otherwise. Used by the client to decide
        /// how to wrap the transport (e.g. TLS for VeNCrypt) before marking it as upgraded.
        #[diplomat::attr(auto, getter = "security_type")]
        pub fn get_security_type(&self) -> Option<Box<SecurityType>> {
            self.0.security_type().map(SecurityType).map(Box::new)
        }

        /// Extracts the RSA-AES (RA2) session cipher when the connector is in the `TransportUpgrade`
        /// state for an RSA-AES handshake. Returns `None` for any other state or security type.
        ///
        /// The returned [`Ra2Cipher`] is a snapshot of the derived keys and nonce counters taken at
        /// this point in the handshake; the client obtains it *before* calling
        /// [`ClientConnector::mark_transport_as_upgraded`], then uses it to encrypt/decrypt all
        /// subsequent transport traffic (the AES-EAX-protected SecurityResult and beyond).
        pub fn get_ra2_cipher(&mut self) -> Option<Box<Ra2Cipher>> {
            let upgrade = self.0.transport_upgrade_type()?;
            let context = upgrade.context()?;
            let any: &dyn core::any::Any = context.as_ref();
            let ra2 = any.downcast_ref::<Ra2Context>()?;
            Some(Box::new(Ra2Cipher(ra2.clone())))
        }

        /// Returns the server's RSA public key while an RSA-AES handshake is paused awaiting the
        /// client's approval (only when the identity opted in via
        /// [`GenericAuthIdentity::set_verify_server_key`]). `None` otherwise. When this returns a
        /// key, the client must either call [`ClientConnector::approve_server_key`] and continue, or
        /// tear down the connection — it must not step the connector again first.
        #[diplomat::attr(auto, getter = "pending_server_rsa_key")]
        pub fn get_pending_server_rsa_key(&self) -> Option<Box<ServerRsaKey>> {
            self.0.pending_server_key().map(ServerRsaKey).map(Box::new)
        }

        /// Approves the server key reported by [`ClientConnector::get_pending_server_rsa_key`],
        /// releasing the handshake pause so the next `step` continues. No-op if not paused.
        pub fn approve_server_key(&mut self) {
            self.0.approve_server_key();
        }
    }

    /// A server's RSA public key surfaced during an RSA-AES handshake for client verification.
    /// The modulus and public exponent are big-endian, unpadded.
    #[diplomat::opaque]
    pub struct ServerRsaKey(pub ironvnc::connector::ServerRsaPublicKey);

    impl ServerRsaKey {
        pub fn modulus<'a>(&'a self) -> &'a [u8] {
            &self.0.modulus
        }

        pub fn public_exponent<'a>(&'a self) -> &'a [u8] {
            &self.0.public_exponent
        }
    }

    /// AES-EAX cipher for an established RSA-AES (RA2) session: the derived AES-128 session keys
    /// plus the per-direction nonce counters, snapshotted out of the connector at the
    /// `TransportUpgrade` state (see [`ClientConnector::get_ra2_cipher`]). After marking the
    /// transport upgraded, the client wraps its socket in a stream that runs every outgoing message
    /// through [`Ra2Cipher::encrypt`] and every incoming frame through [`Ra2Cipher::decrypt`].
    ///
    /// Each call advances the corresponding nonce counter, so messages must be processed strictly in
    /// order; the two directions are independent.
    // RA2 crypto context (keys + nonces) — dispose to drop secrets promptly.
    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct Ra2Cipher(pub Ra2Context);

    impl Ra2Cipher {
        /// Encrypts one plaintext RFB message into a complete RA2 wire frame written to `output`,
        /// returning the number of bytes written. Frame layout:
        /// `[u16 big-endian plaintext length][ciphertext || 16-byte MAC]`. Advances the client
        /// (outgoing) nonce.
        pub fn encrypt(&mut self, plaintext: &[u8], output: &mut WriteBuf) -> Result<usize, Box<IronVncError>> {
            let encrypted = self.0.encrypt(plaintext)?;
            let written = RsaAesMessage {
                encrypted_message: VncSlice::from_slice(&encrypted),
            }
            .encode_buf(&mut output.0)?;
            Ok(written)
        }

        /// Decrypts one complete RA2 wire frame (as produced by [`Ra2Cipher::encrypt`] on the peer)
        /// into its plaintext RFB message, written to `output`; returns the plaintext length. `frame`
        /// must be exactly one whole frame (the 2-byte length header plus its `length + 16` body).
        /// Advances the server (incoming) nonce.
        pub fn decrypt(&mut self, frame: &[u8], output: &mut WriteBuf) -> Result<usize, Box<IronVncError>> {
            let message = RsaAesMessage::decode(frame)?;

            // `decode` does not require the buffer to be exhausted, so reject a frame with trailing
            // bytes rather than silently dropping them: the caller reports only the plaintext length
            // and could not otherwise tell its receive stream had desynchronized.
            if message.frame_length() != frame.len() {
                return Err(ironvnc::core::Error::InvalidMessage {
                    name: "RsaAesMessage",
                    field: "frame",
                    reason: "frame contains trailing bytes after the message",
                }
                .into());
            }

            let plaintext = self.0.decrypt(message)?;
            output.0.write_slice(&plaintext);
            Ok(plaintext.len())
        }
    }

    #[diplomat::opaque_mut]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct GenericAuthIdentity(pub Option<ironvnc::connector::GenericAuthIdentity>);

    impl GenericAuthIdentity {
        /// # Panics
        ///
        /// Panics if failed to create a rand.
        pub fn new_with_os_rand(username: &str, password: &str) -> Box<GenericAuthIdentity> {
            let username = if username.is_empty() { None } else { Some(username) };
            let password = if password.is_empty() { None } else { Some(password) };
            let rand = ChaCha20Rng::try_from_rng(&mut SysRng).expect("failed to build ChaCha20Rng");

            Box::new(GenericAuthIdentity(Some(ironvnc::connector::GenericAuthIdentity::new(
                username.map(String::from),
                password.map(String::from).map(Secret::new),
                Some(Box::new(rand)),
            ))))
        }

        /// Opts this identity into server RSA-key verification: RSA-AES (RA2) handshakes will pause
        /// after receiving the server's public key so the client can verify/pin it (via
        /// [`ClientConnector::get_pending_server_rsa_key`] / [`ClientConnector::approve_server_key`])
        /// before any credentials are sent. No effect on other security types.
        #[diplomat::attr(auto, setter = "verify_server_key")]
        pub fn set_verify_server_key(&mut self, verify: bool) {
            if let Some(identity) = &mut self.0 {
                identity.verify_server_key = verify;
            }
        }
    }

    #[diplomat::opaque_mut]
    pub struct SecuritySelector(pub Option<Box<dyn ironvnc::connector::SecuritySelector>>);

    impl SecuritySelector {
        pub fn new_iron_security_selector() -> Box<SecuritySelector> {
            Box::new(SecuritySelector(Some(Box::new(IronSecuritySelector))))
        }

        /// Like [`Self::new_iron_security_selector`] but also selects the UltraVNC DSM encryption
        /// plugin type (115) when the server offers it. Use this only when the client actually has a
        /// DSM plugin available; the plain selector must stay DSM-free so a plugin-less client never
        /// picks 115 and stalls at the transport upgrade.
        pub fn new_iron_security_selector_with_dsm_plugin() -> Box<SecuritySelector> {
            Box::new(SecuritySelector(Some(Box::new(DsmSecuritySelector))))
        }
    }

    #[diplomat::opaque]
    pub struct TransportUpgrade<'a>(pub &'a dyn ironvnc::connector::TransportUpgrade);
}

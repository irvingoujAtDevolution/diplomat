#[diplomat::bridge]
pub mod ffi {

    use ironvnc::connector::Sequence as _;
    use ironvnc::core::Secret;
    use ironvnc_cfg::{IronClientInitCreator, IronSecuritySelector, IronServerInitDecoderProvider};
    use rand::SeedableRng as _;
    use rand::rngs::{ChaCha20Rng, SysRng};

    use crate::connector::connector_state::ffi::ClientConnectorState;
    use crate::connector::ffi::NextFrameInfo;
    use crate::consume;
    use crate::core::security::ffi::SecurityType;
    use crate::core::write_buf::ffi::WriteBuf;
    use crate::error::ffi::{IronVncError, IronVncErrorKind};

    #[diplomat::opaque]
    pub struct ClientConnector(pub ironvnc::connector::ClientConnector);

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
            ))))
        }

        pub fn get_state<'a>(&'a self) -> Box<ClientConnectorState<'a>> {
            Box::new(ClientConnectorState(&self.0.state))
        }

        pub fn next_frame_info(&self) -> Option<Box<NextFrameInfo>> {
            self.0.next_frame_info().map(NextFrameInfo).map(Box::new)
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
        pub fn get_security_type(&self) -> Option<Box<SecurityType>> {
            self.0.security_type().map(SecurityType).map(Box::new)
        }
    }

    #[diplomat::opaque]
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
    }

    #[diplomat::opaque]
    pub struct SecuritySelector(pub Option<Box<dyn ironvnc::connector::SecuritySelector>>);

    impl SecuritySelector {
        pub fn new_iron_security_selector() -> Box<SecuritySelector> {
            Box::new(SecuritySelector(Some(Box::new(IronSecuritySelector))))
        }
    }

    #[diplomat::opaque]
    pub struct TransportUpgrade<'a>(pub &'a dyn ironvnc::connector::TransportUpgrade);
}

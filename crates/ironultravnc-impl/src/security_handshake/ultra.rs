use alloc::boxed::Box;
use core::any::Any;

use ironultravnc_pdu::UltraAuthRepeat;
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, GenericAuthIdentity, NextFrameInfo, SecurityHandshake,
    SecuritySelector, Sequence, ServerRsaPublicKey, State, decode_security_types, encode_selected_security_type,
    expect_next_frame,
};
use ironvnc_core::{Decode as _, SecurityType, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::{ProtocolVersion, SecurityChoiceV33, SecurityListV37};
use tracing::debug;

#[rustfmt::skip]
#[cfg(feature = "arbitrary")]
pub use arbitrary_impl::*;

#[derive(Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UltraAuthIdentity(GenericAuthIdentity);

impl TryFrom<&mut GenericAuthIdentity> for UltraAuthIdentity {
    type Error = ConnectorError;

    fn try_from(auth_identity: &mut GenericAuthIdentity) -> Result<Self, Self::Error> {
        Ok(UltraAuthIdentity(GenericAuthIdentity {
            password: auth_identity.password.take(),
            username: auth_identity.username.take(),
            rand: auth_identity.rand.take(),
            verify_server_key: auth_identity.verify_server_key,
        }))
    }
}

#[derive(Debug, Default)]
pub enum UltraSecurityHandshakeState {
    #[default]
    UltraAuthRepeat,
    SecurityExchange,
    SecurityHandshake {
        handshake: Box<dyn SecurityHandshake<SecurityType>>,
    },
    Finished,
}

impl State for UltraSecurityHandshakeState {
    fn name(&self) -> &'static str {
        match &self {
            UltraSecurityHandshakeState::UltraAuthRepeat => "AuthRepeat",
            UltraSecurityHandshakeState::SecurityExchange => "SecurityExchange",
            UltraSecurityHandshakeState::SecurityHandshake { .. } => "SecurityHandshake",
            UltraSecurityHandshakeState::Finished => "Finished",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, UltraSecurityHandshakeState::Finished)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
pub struct UltraSecurityHandshake {
    security_selector: Box<dyn SecuritySelector>,
    identity: UltraAuthIdentity,
    version: ProtocolVersion,
    state: UltraSecurityHandshakeState,
}

impl UltraSecurityHandshake {
    pub fn new(
        identity: UltraAuthIdentity,
        security_selector: Box<dyn SecuritySelector>,
        version: ProtocolVersion,
    ) -> Self {
        UltraSecurityHandshake {
            identity,
            security_selector,
            state: Default::default(),
            version,
        }
    }
}

impl Sequence for UltraSecurityHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &mut self.state {
            UltraSecurityHandshakeState::UltraAuthRepeat => {
                let _ = UltraAuthRepeat::decode(input).map_err(ConnectorError::payload)?;

                self.state = UltraSecurityHandshakeState::SecurityExchange;

                Ok(0)
            }
            UltraSecurityHandshakeState::SecurityExchange => {
                let security_types = decode_security_types(input, self.version)?;

                let handshake = self
                    .security_selector
                    .select_security(&security_types, self.version, &mut self.identity.0)?
                    .ok_or_else(|| ConnectorError::general("Ultra server did not send any supported security type"))?;

                let security_type = handshake.security_type();

                debug!(%security_type, "Selected security type");

                let written = encode_selected_security_type(output, security_type, self.version)?;

                self.state = UltraSecurityHandshakeState::SecurityHandshake { handshake };

                Ok(written)
            }
            UltraSecurityHandshakeState::SecurityHandshake { handshake } => {
                let written = handshake.step(input, output)?;

                if handshake.state().is_terminal() {
                    self.state = UltraSecurityHandshakeState::Finished;
                }

                Ok(written)
            }
            UltraSecurityHandshakeState::Finished => Err(ConnectorError::general("Ultra authentication is finished")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            UltraSecurityHandshakeState::UltraAuthRepeat => Some(expect_next_frame!(UltraAuthRepeat)),
            UltraSecurityHandshakeState::SecurityExchange => {
                if self.version >= ProtocolVersion::V3_7 {
                    Some(expect_next_frame!(SecurityListV37))
                } else {
                    Some(expect_next_frame!(SecurityChoiceV33))
                }
            }
            UltraSecurityHandshakeState::SecurityHandshake { handshake, .. } => handshake.next_frame_info(),
            UltraSecurityHandshakeState::Finished => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for UltraSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ULTRA
    }

    // Ultra negotiates an inner handshake (via the shared selector, so it may be RSA-AES). Forward
    // the server-key approval hooks to it, otherwise an inner handshake that pauses for key
    // verification would be unreachable and the connector would stall.
    fn pending_server_key(&self) -> Option<ServerRsaPublicKey> {
        if let UltraSecurityHandshakeState::SecurityHandshake { handshake } = &self.state {
            handshake.pending_server_key()
        } else {
            None
        }
    }

    fn approve_server_key(&mut self) {
        if let UltraSecurityHandshakeState::SecurityHandshake { handshake } = &mut self.state {
            handshake.approve_server_key();
        }
    }
}

#[cfg(feature = "arbitrary")]
mod arbitrary_impl {
    #![allow(clippy::multiple_inherent_impl, reason = "optional impl block implements arbitrary")]

    use arbitrary::{Result, Unstructured};

    use super::{
        Box, SecurityHandshake, SecuritySelector, SecurityType, UltraSecurityHandshake, UltraSecurityHandshakeState,
    };

    #[cfg(feature = "arbitrary")]
    impl UltraSecurityHandshake {
        pub fn arbitrary<H: UltraArbitraryHandshake>(
            u: &mut Unstructured<'_>,
            security_selector: Box<dyn SecuritySelector>,
        ) -> Result<Self> {
            Ok(Self {
                security_selector,
                identity: u.arbitrary()?,
                version: u.arbitrary()?,
                state: UltraSecurityHandshakeState::arbitrary::<H>(u)?,
            })
        }
    }

    #[cfg(feature = "arbitrary")]
    pub trait UltraArbitraryHandshake {
        fn arbitrary_handshake(u: &mut Unstructured<'_>) -> Result<Box<dyn SecurityHandshake<SecurityType>>>;
    }

    #[cfg(feature = "arbitrary")]
    impl UltraSecurityHandshakeState {
        fn arbitrary<H: UltraArbitraryHandshake>(u: &mut Unstructured<'_>) -> Result<Self> {
            match u.choose_index(3)? {
                0 => Ok(UltraSecurityHandshakeState::UltraAuthRepeat),
                1 => Ok(UltraSecurityHandshakeState::SecurityExchange),
                2 => Ok(UltraSecurityHandshakeState::SecurityHandshake {
                    handshake: H::arbitrary_handshake(u)?,
                }),
                3 => Ok(UltraSecurityHandshakeState::Finished),
                _ => unreachable!(),
            }
        }
    }
}

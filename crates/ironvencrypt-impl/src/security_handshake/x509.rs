use core::any::Any;

use ironvencrypt_pdu::VeNCryptSecuritySubtype;
use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, State,
    TransportUpgrade,
};
use ironvnc_core::WriteBuf;
use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};

use super::TlsTransportUpgradeType;
use crate::{VeNCryptIdentSecurityHandshake, VeNCryptPlainSecurityHandshake};

#[derive(Debug, Default, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
enum VeNCryptX509State {
    #[default]
    TransportUpgrade,
    Handshake,
    Final,
}

impl State for VeNCryptX509State {
    fn name(&self) -> &'static str {
        match &self {
            VeNCryptX509State::TransportUpgrade => "TransportUpgrade",
            VeNCryptX509State::Handshake => "Handshake",
            VeNCryptX509State::Final => "Final",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, VeNCryptX509State::Final)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug)]
pub struct VeNCryptX509Handshake {
    handshake_impl: VeNCryptX509HandshakeImpl,
    state: VeNCryptX509State,
}

#[derive(Debug)]
enum VeNCryptX509HandshakeImpl {
    None(NoSecurityHandshake),
    Vnc(VncAuthenticationHandshake),
    Plain(VeNCryptPlainSecurityHandshake),
    Ident(VeNCryptIdentSecurityHandshake),
}

impl VeNCryptX509Handshake {
    pub fn none(handshake: NoSecurityHandshake) -> Self {
        Self {
            handshake_impl: VeNCryptX509HandshakeImpl::None(handshake),
            state: Default::default(),
        }
    }

    pub fn vnc(handshake: VncAuthenticationHandshake) -> Self {
        Self {
            handshake_impl: VeNCryptX509HandshakeImpl::Vnc(handshake),
            state: Default::default(),
        }
    }

    pub fn plain(handshake: VeNCryptPlainSecurityHandshake) -> Self {
        Self {
            handshake_impl: VeNCryptX509HandshakeImpl::Plain(handshake),
            state: Default::default(),
        }
    }

    pub fn ident(handshake: VeNCryptIdentSecurityHandshake) -> Self {
        Self {
            handshake_impl: VeNCryptX509HandshakeImpl::Ident(handshake),
            state: Default::default(),
        }
    }
}

impl Sequence for VeNCryptX509Handshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        let (written, next_state) = match &self.state {
            VeNCryptX509State::TransportUpgrade => (0, VeNCryptX509State::TransportUpgrade),
            VeNCryptX509State::Handshake => {
                let (written, is_terminal) = match &mut self.handshake_impl {
                    // for None security handshake we want just make a state transaction to Final
                    VeNCryptX509HandshakeImpl::None(_) => (0, true),
                    VeNCryptX509HandshakeImpl::Vnc(handshake) => {
                        let written = handshake.step(input, output)?;

                        (written, handshake.state().is_terminal())
                    }
                    VeNCryptX509HandshakeImpl::Plain(handshake) => {
                        let written = handshake.step(input, output)?;

                        (written, handshake.state().is_terminal())
                    }
                    VeNCryptX509HandshakeImpl::Ident(handshake) => {
                        let written = handshake.step(input, output)?;

                        (written, handshake.state().is_terminal())
                    }
                };

                let next_state = if is_terminal {
                    VeNCryptX509State::Final
                } else {
                    VeNCryptX509State::Handshake
                };

                (written, next_state)
            }
            VeNCryptX509State::Final => {
                return Err(ConnectorError::general("VeNCrypt TLS authentication has finished"));
            }
        };

        self.state = next_state;

        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            VeNCryptX509State::TransportUpgrade => None,
            VeNCryptX509State::Handshake => match &self.handshake_impl {
                VeNCryptX509HandshakeImpl::None(handshake) => handshake.next_frame_info(),
                VeNCryptX509HandshakeImpl::Vnc(handshake) => handshake.next_frame_info(),
                VeNCryptX509HandshakeImpl::Plain(handshake) => handshake.next_frame_info(),
                VeNCryptX509HandshakeImpl::Ident(handshake) => handshake.next_frame_info(),
            },
            VeNCryptX509State::Final => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<VeNCryptSecuritySubtype> for VeNCryptX509Handshake {
    fn security_type(&self) -> VeNCryptSecuritySubtype {
        match self.handshake_impl {
            VeNCryptX509HandshakeImpl::None(..) => VeNCryptSecuritySubtype::X509None,
            VeNCryptX509HandshakeImpl::Vnc(..) => VeNCryptSecuritySubtype::X509Vnc,
            VeNCryptX509HandshakeImpl::Plain(..) => VeNCryptSecuritySubtype::X509Plain,
            VeNCryptX509HandshakeImpl::Ident(..) => VeNCryptSecuritySubtype::X509Ident,
        }
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if let VeNCryptX509State::TransportUpgrade = self.state {
            Some(Box::new(TlsTransportUpgradeType))
        } else {
            None
        }
    }

    fn mark_transport_as_upgraded(&mut self) {
        debug_assert_eq!(
            self.state,
            VeNCryptX509State::TransportUpgrade,
            "VeNCryptTlsHandshake is not in TransportUpgrade state"
        );
        self.state = VeNCryptX509State::Handshake
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VeNCryptX509Handshake {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(match u.choose_index(4)? {
            0 => VeNCryptX509Handshake::none(NoSecurityHandshake),
            1 => VeNCryptX509Handshake::vnc(VncAuthenticationHandshake::arbitrary(u)?),
            2 => VeNCryptX509Handshake::plain(VeNCryptPlainSecurityHandshake::arbitrary(u)?),
            3 => VeNCryptX509Handshake::ident(VeNCryptIdentSecurityHandshake::arbitrary(u)?),
            _ => unreachable!(),
        })
    }
}

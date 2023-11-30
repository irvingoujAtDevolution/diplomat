use core::any::Any;

use ironvencrypt_pdu::VeNCryptSecuritySubtype;
use ironvnc_pdu::write_buf::WriteBuf;

use crate::security_handshake::vencrypt::plain::VeNCryptPlainSecurityHandshake;
use crate::security_handshake::{
    NoSecurityHandshake, SecurityHandshake, TransportUpgradeType, VncAuthenticationHandshake,
};
use crate::{Error, NextFrameInfo, Sequence, State};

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
}

impl Sequence for VeNCryptX509Handshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> Result<usize, Error> {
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
                };

                let next_state = if is_terminal {
                    VeNCryptX509State::Final
                } else {
                    VeNCryptX509State::Handshake
                };

                (written, next_state)
            }
            VeNCryptX509State::Final => return Err(Error::new("VeNCrypt TLS authentication has finished")),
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
        }
    }
    fn transport_upgrade_type(&mut self) -> Option<TransportUpgradeType> {
        if let VeNCryptX509State::TransportUpgrade = self.state {
            Some(TransportUpgradeType::TLS)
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
        Ok(match u.choose_index(3)? {
            0 => VeNCryptX509Handshake::none(crate::security_handshake::NoSecurityHandshake),
            1 => VeNCryptX509Handshake::vnc(crate::security_handshake::VncAuthenticationHandshake::arbitrary(u)?),
            2 => VeNCryptX509Handshake::plain(
                crate::security_handshake::vencrypt::plain::VeNCryptPlainSecurityHandshake::arbitrary(u)?,
            ),
            _ => unreachable!(),
        })
    }
}

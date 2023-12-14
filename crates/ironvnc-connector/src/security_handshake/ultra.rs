use ironvnc_core::{SecurityType, WriteBuf};

use crate::client::GenericAuthIdentity;
use crate::security_handshake::SecurityHandshake;
use crate::{Error, NextFrameInfo, Sequence, State};

// TODO(@CBenoit): move to `ironultravnc-impl`

#[derive(Copy, Clone, Debug)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UltraSecurityHandshake;

impl UltraSecurityHandshake {
    pub fn new(_: GenericAuthIdentity) -> Self {
        Self
    }
}

impl Sequence for UltraSecurityHandshake {
    fn step(&mut self, _: &[u8], _: &mut WriteBuf) -> Result<usize, Error> {
        Err(Error::new("Ultra security handshake doesn't authenticate"))
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        None
    }

    fn state(&self) -> &dyn State {
        &()
    }
}

impl SecurityHandshake<SecurityType> for UltraSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::ULTRA
    }
}

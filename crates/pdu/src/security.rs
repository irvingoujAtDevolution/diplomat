//! Messages specific to a certain security type

use core::fmt;

use crate::cursor::{ReadCursor, WriteCursor};
use crate::{Error, Pdu, PduDecode, PduEncode, PduHint};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VncAuthenticationPduHint {
    Challenge,
    Response,
}

impl fmt::Debug for VncAuthenticationPduHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VncAuthenticationPduHint::{}", self.as_str())
    }
}

impl PduHint for VncAuthenticationPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Challenge => "Challenge",
            Self::Response => "Response",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

/// [VNC Authentication](https://www.rfc-editor.org/rfc/rfc6143#section-7.2.2)
///
/// A random 16-byte challenge.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationChallenge {
    pub challenge: [u8; Self::FIXED_PART_SIZE],
}

impl_pdu_pod!(VncAuthenticationChallenge);

impl Pdu for VncAuthenticationChallenge {
    const HINT: &'static dyn PduHint = &VncAuthenticationPduHint::Challenge;

    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VncAuthenticationChallenge {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(&self.challenge);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for VncAuthenticationChallenge {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            challenge: src.read_array(),
        })
    }
}

/// [VNC Authentication](https://www.rfc-editor.org/rfc/rfc6143#section-7.2.2)
///
/// Encrypted challenge with DES, using a password supplied by the user as the key.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct VncAuthenticationResponse {
    pub response: [u8; Self::FIXED_PART_SIZE],
}

impl_pdu_pod!(VncAuthenticationResponse);

impl Pdu for VncAuthenticationResponse {
    const HINT: &'static dyn PduHint = &VncAuthenticationPduHint::Response;

    const FIXED_PART_SIZE: usize = 16;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduEncode for VncAuthenticationResponse {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(&self.response);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        Self::HINT
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> PduDecode<'de> for VncAuthenticationResponse {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            response: src.read_array(),
        })
    }
}

// TODO: other security types…
// NOTE: "exotic" security types should go into a separate "extension" crate

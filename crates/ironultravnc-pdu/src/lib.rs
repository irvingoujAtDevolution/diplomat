#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use ironvnc_core::{
    Decode, Encode, Error, ErrorContext, FindLength, Hint, ReadCursor, StaticHint, WriteCursor, ensure_fixed_part_size,
    impl_pdu_pod,
};

pub mod chat;
pub mod file_transfer;
pub mod mslogon2;

const ULTRA_AUTH_REPEAT_ID: u32 = u32::MAX;

#[derive(Debug)]
pub struct UltraAuthRepeatHint;

impl Hint for UltraAuthRepeatHint {
    fn as_str(&self) -> &'static str {
        "UltraAuthRepeat"
    }
}

/// Special message that UltraVNC server sends to identify as Ultra server to the client during handshake.
/// After this message, the authentication sequence restarts.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UltraAuthRepeat;

impl FindLength for UltraAuthRepeat {
    const FIXED_PART_SIZE: usize = 4;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl_pdu_pod!(UltraAuthRepeat);

impl StaticHint for UltraAuthRepeat {
    const HINT: &'static dyn Hint = &UltraAuthRepeatHint;
}

impl Encode for UltraAuthRepeat {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(ULTRA_AUTH_REPEAT_ID);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for UltraAuthRepeat {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let val = src.read_u32();

        if val == ULTRA_AUTH_REPEAT_ID {
            Ok(Self)
        } else {
            Err(Error::Other {
                context: ErrorContext::new("failed to decode UltraAuthRepeat")
                    .with_reason(alloc::format!("expected UltraAuthRepeat, but got {val}")),
            })
        }
    }
}

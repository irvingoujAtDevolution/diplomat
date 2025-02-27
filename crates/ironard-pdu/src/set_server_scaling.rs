use ironvnc_core::{
    BodyFindLength, ClientPdu, DecodeBody, EncodeBody, Error, Hint, Padding, ReadCursor, StaticHint, TypeTag,
    WriteCursor, ensure_body_fixed_part_size, impl_pdu_pod,
};

use crate::ArdClientPduHint;

/// ArdSetServerScaling is sent to change the scaling factor on the server.
///
/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/812f399f016d9d8b45c4059633a066b105ca9423/include/freevnc/ard.h#L140-L146
#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdSetServerScaling {
    pub scaling_factor: f64,
}

impl_pdu_pod!(ArdSetServerScaling);

impl ClientPdu for ArdSetServerScaling {}

impl StaticHint for ArdSetServerScaling {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdSetServerScaling;
}

impl TypeTag for ArdSetServerScaling {
    const MESSAGE_TYPE: u8 = 8;
}

impl BodyFindLength for ArdSetServerScaling {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 8 /* scaling_factor */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdSetServerScaling {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        Ok(Self {
            scaling_factor: src.read_f64(),
        })
    }
}

impl EncodeBody for ArdSetServerScaling {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);

        dst.write_f64(self.scaling_factor);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

// we need to implement PartialEq manually for ArdDisplay2.
// When doing fuzzing round trip check, ArdDisplay2::backing_scale_factor(or ArdDisplay2::display_scale_factor) can be NaN,
// but comparing two NaN is always false so the test case never completes successfully
impl PartialEq for ArdSetServerScaling {
    fn eq(&self, other: &Self) -> bool {
        self.scaling_factor == other.scaling_factor || (self.scaling_factor.is_nan() && other.scaling_factor.is_nan())
        // assume that two NaN is always equal
    }
}

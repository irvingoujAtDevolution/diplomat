use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::padding::Padding;
use ironvnc_pdu::{
    cast_length, ensure_body_fixed_part_size, impl_pdu_pod, Error, PduHint, TypedPdu, TypedPduDecode, TypedPduEncode,
};

use crate::ArdClientPduHint;

pub const ARD_MSG_GESTURE_EVENT_ID: u8 = 23;
pub const ARD_SCROLL_WHEEL_EVENT_ID: u8 = 11;

/// [NSEventPhaseNone](https://developer.apple.com/documentation/appkit/nseventphase/nseventphasenone)
pub const NSEVENT_PHASE_NONE: u32 = 0;
/// [NSEventPhaseBegan](https://developer.apple.com/documentation/appkit/nseventphase/nseventphasebegan)
pub const NSEVENT_PHASE_BEGAN: u32 = 1 << 0;
/// [NSEventPhaseEnded](https://developer.apple.com/documentation/appkit/nseventphase/nseventphaseended)
pub const NSEVENT_PHASE_ENDED: u32 = 1 << 3;
/// [NSEventPhaseCancelled](https://developer.apple.com/documentation/appkit/nseventphase/nseventphasecancelled)
pub const NSEVENT_PHASE_CANCELLED: u32 = 1 << 4;

/// This message is not publicly available and has been reversed [in FreeVNC][Source]
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/996306be260ae6bbd59156d2ac2a17fc05613cea/include/freevnc/ard.h#L413-L436
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdScrollWheelEvent {
    pub version: u16,
    pub tp: u16,
    pub delta_x: i16,
    pub delta_y: i16,
    pub delta_z: i16,
    pub fixed_delta_x: u32,
    pub fixed_delta_y: u32,
    pub fixed_delta_z: u32,
    pub point_delta_x: u32,
    pub point_delta_y: u32,
    pub point_delta_z: u32,
    pub scroll_phase: u32,
    pub momentum_phase: u32,
    pub scroll_count: u32,
    pub flags: u32,
    pub x: u16,
    pub y: u16,
}

impl TypedPdu for ArdScrollWheelEvent {
    const HINT: &'static dyn PduHint = &ArdClientPduHint::ArdScrollWheelEvent;
    const MESSAGE_TYPE: u8 = ARD_MSG_GESTURE_EVENT_ID;
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* size */ + 2 /* version */ + 2 /* type */
        + 2 /* delta x */           + 2 /* delta y */           + 2 /* delta z */
        + 4 /* fixed_delta x */     + 4 /* fixed_delta y */     + 4 /* fixed_delta z */
        + 4 /* point delta x */     + 4 /* point delta y */     + 4 /* point delta z  */
        + 4 /* scroll phase */      + 4 /* momentum phase */    + 4 /* scroll count */
        + 4 /* flags */             + 2 /* x */                 + 2 /* y */;

    fn find_body_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::BODY_FIXED_PART_SIZE)
    }
}

impl TypedPduEncode for ArdScrollWheelEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);

        // Writing data size of the following data.
        dst.write_u16(cast_length!(
            Self::BODY_FIXED_PART_SIZE - 1 /* padding */  - 2, /* size */
            "data size"
        )?);

        dst.write_u16(self.version);
        dst.write_u16(self.tp);

        dst.write_i16(self.delta_x);
        dst.write_i16(self.delta_y);
        dst.write_i16(self.delta_z);

        dst.write_u32(self.fixed_delta_x);
        dst.write_u32(self.fixed_delta_y);
        dst.write_u32(self.fixed_delta_z);

        dst.write_u32(self.point_delta_x);
        dst.write_u32(self.point_delta_y);
        dst.write_u32(self.point_delta_z);

        dst.write_u32(self.scroll_phase);
        dst.write_u32(self.momentum_phase);
        dst.write_u32(self.scroll_count);
        dst.write_u32(self.flags);

        dst.write_u16(self.x);
        dst.write_u16(self.y);

        Ok(())
    }

    fn hint(&self) -> &'static dyn PduHint {
        <Self as TypedPdu>::HINT
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl<'de> TypedPduDecode<'de> for ArdScrollWheelEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let _size = usize::from(src.read_u16());

        Ok(Self {
            version: src.read_u16(),
            tp: src.read_u16(),
            delta_x: src.read_i16(),
            delta_y: src.read_i16(),
            delta_z: src.read_i16(),
            fixed_delta_x: src.read_u32(),
            fixed_delta_y: src.read_u32(),
            fixed_delta_z: src.read_u32(),
            point_delta_x: src.read_u32(),
            point_delta_y: src.read_u32(),
            point_delta_z: src.read_u32(),
            scroll_phase: src.read_u32(),
            momentum_phase: src.read_u32(),
            scroll_count: src.read_u32(),
            flags: src.read_u32(),
            x: src.read_u16(),
            y: src.read_u16(),
        })
    }
}

impl_pdu_pod!(ArdScrollWheelEvent);

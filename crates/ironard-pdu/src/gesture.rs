use ironvnc_core::{
    BodyFindLength, ClientPdu, DecodeBody, EncodeBody, Error, Hint, Padding, ReadCursor, StaticHint, TypeTag,
    WriteCursor, ensure_body_fixed_part_size, impl_pdu_pod,
};

use crate::{
    ARD_GESTURE_EVENT_LOOKUP_ID, ARD_GESTURE_EVENT_MAGNIFY_ID, ARD_GESTURE_EVENT_PAGE_SWIPE_ID,
    ARD_GESTURE_EVENT_ROTATION_ID, ARD_MSG_GESTURE_EVENT_ID, ArdClientPduHint,
};

/// Magnification gesture sent through an ARD session.
///
/// This message is not publicly documented. Its layout was reversed in
/// [FreeVNC][source].
///
/// [source]: https://github.com/Devolutions/freevnc/blob/b271cc7c7017a475e441ae019b3f8d8855b3a900/include/freevnc/ard.h#L323-L334
#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdMagnifyEvent {
    pub scale_factor: f64,
    pub x: u16,
    pub y: u16,
}

impl_pdu_pod!(ArdMagnifyEvent);

impl ClientPdu for ArdMagnifyEvent {}

impl StaticHint for ArdMagnifyEvent {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdMagnifyEvent;
}

impl TypeTag for ArdMagnifyEvent {
    const MESSAGE_TYPE: u8 = ARD_MSG_GESTURE_EVENT_ID;
}

impl BodyFindLength for ArdMagnifyEvent {
    const BODY_FIXED_PART_SIZE: usize =
        1 /* padding */ + 2 /* size */ + 2 /* version */ + 2 /* type */ + 8 /* scale factor */ + 2 /* x */ + 2 /* y */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdMagnifyEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let _size = src.read_u16();
        let _version = src.read_u16();
        let _type = src.read_u16();

        Ok(Self {
            scale_factor: src.read_f64(),
            x: src.read_u16(),
            y: src.read_u16(),
        })
    }
}

impl EncodeBody for ArdMagnifyEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);
        dst.write_u16(16);
        dst.write_u16(1);
        dst.write_u16(ARD_GESTURE_EVENT_MAGNIFY_ID);
        dst.write_f64(self.scale_factor);
        dst.write_u16(self.x);
        dst.write_u16(self.y);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl PartialEq for ArdMagnifyEvent {
    fn eq(&self, other: &Self) -> bool {
        self.scale_factor.to_bits() == other.scale_factor.to_bits() && self.x == other.x && self.y == other.y
    }
}

/// Rotation gesture sent through an ARD session.
///
/// This message is not publicly documented. Its layout was reversed in
/// [FreeVNC][source].
///
/// [source]: https://github.com/Devolutions/freevnc/blob/b271cc7c7017a475e441ae019b3f8d8855b3a900/include/freevnc/ard.h#L348-L359
#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdRotationEvent {
    pub rotation: f64,
    pub x: u16,
    pub y: u16,
}

impl_pdu_pod!(ArdRotationEvent);

impl ClientPdu for ArdRotationEvent {}

impl StaticHint for ArdRotationEvent {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdRotationEvent;
}

impl TypeTag for ArdRotationEvent {
    const MESSAGE_TYPE: u8 = ARD_MSG_GESTURE_EVENT_ID;
}

impl BodyFindLength for ArdRotationEvent {
    const BODY_FIXED_PART_SIZE: usize =
        1 /* padding */ + 2 /* size */ + 2 /* version */ + 2 /* type */ + 8 /* rotation */ + 2 /* x */ + 2 /* y */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdRotationEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let _size = src.read_u16();
        let _version = src.read_u16();
        let _type = src.read_u16();

        Ok(Self {
            rotation: src.read_f64(),
            x: src.read_u16(),
            y: src.read_u16(),
        })
    }
}

impl EncodeBody for ArdRotationEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);
        dst.write_u16(16);
        dst.write_u16(1);
        dst.write_u16(ARD_GESTURE_EVENT_ROTATION_ID);
        dst.write_f64(self.rotation);
        dst.write_u16(self.x);
        dst.write_u16(self.y);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl PartialEq for ArdRotationEvent {
    fn eq(&self, other: &Self) -> bool {
        self.rotation.to_bits() == other.rotation.to_bits() && self.x == other.x && self.y == other.y
    }
}

/// Page-swipe gesture sent through an ARD session.
///
/// This message is not publicly documented. Its layout was reversed in
/// [FreeVNC][source].
///
/// [source]: https://github.com/Devolutions/freevnc/blob/b271cc7c7017a475e441ae019b3f8d8855b3a900/include/freevnc/ard.h#L361-L381
#[derive(Debug, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdPageSwipeEvent {
    pub motion: u32,
    pub swipe_mask: u32,
    pub progress: f32,
    pub position_x: f32,
    pub position_y: f32,
    pub velocity_x: f32,
    pub velocity_y: f32,
    pub velocity_z: f32,
    pub flag_bits: u32,
    pub flavor: u32,
    pub mouse_x: u16,
    pub mouse_y: u16,
}

impl_pdu_pod!(ArdPageSwipeEvent);

impl ClientPdu for ArdPageSwipeEvent {}

impl StaticHint for ArdPageSwipeEvent {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdPageSwipeEvent;
}

impl TypeTag for ArdPageSwipeEvent {
    const MESSAGE_TYPE: u8 = ARD_MSG_GESTURE_EVENT_ID;
}

impl BodyFindLength for ArdPageSwipeEvent {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* size */ + 2 /* version */ + 2 /* type */
        + 4 /* motion */ + 4 /* swipe mask */ + 4 /* progress */ + 4 /* position x */ + 4 /* position y */
        + 4 /* velocity x */ + 4 /* velocity y */ + 4 /* velocity z */ + 4 /* flag bits */ + 4 /* flavor */
        + 2 /* mouse x */ + 2 /* mouse y */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdPageSwipeEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let _size = src.read_u16();
        let _version = src.read_u16();
        let _type = src.read_u16();

        Ok(Self {
            motion: src.read_u32(),
            swipe_mask: src.read_u32(),
            progress: src.read_f32(),
            position_x: src.read_f32(),
            position_y: src.read_f32(),
            velocity_x: src.read_f32(),
            velocity_y: src.read_f32(),
            velocity_z: src.read_f32(),
            flag_bits: src.read_u32(),
            flavor: src.read_u32(),
            mouse_x: src.read_u16(),
            mouse_y: src.read_u16(),
        })
    }
}

impl EncodeBody for ArdPageSwipeEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);
        dst.write_u16(48);
        dst.write_u16(1);
        dst.write_u16(ARD_GESTURE_EVENT_PAGE_SWIPE_ID);
        dst.write_u32(self.motion);
        dst.write_u32(self.swipe_mask);
        dst.write_f32(self.progress);
        dst.write_f32(self.position_x);
        dst.write_f32(self.position_y);
        dst.write_f32(self.velocity_x);
        dst.write_f32(self.velocity_y);
        dst.write_f32(self.velocity_z);
        dst.write_u32(self.flag_bits);
        dst.write_u32(self.flavor);
        dst.write_u16(self.mouse_x);
        dst.write_u16(self.mouse_y);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

impl PartialEq for ArdPageSwipeEvent {
    fn eq(&self, other: &Self) -> bool {
        self.motion == other.motion
            && self.swipe_mask == other.swipe_mask
            && self.progress.to_bits() == other.progress.to_bits()
            && self.position_x.to_bits() == other.position_x.to_bits()
            && self.position_y.to_bits() == other.position_y.to_bits()
            && self.velocity_x.to_bits() == other.velocity_x.to_bits()
            && self.velocity_y.to_bits() == other.velocity_y.to_bits()
            && self.velocity_z.to_bits() == other.velocity_z.to_bits()
            && self.flag_bits == other.flag_bits
            && self.flavor == other.flavor
            && self.mouse_x == other.mouse_x
            && self.mouse_y == other.mouse_y
    }
}

/// Lookup gesture sent through an ARD session.
///
/// This message is not publicly documented. Its layout was reversed in
/// [FreeVNC][source].
///
/// [source]: https://github.com/Devolutions/freevnc/blob/b271cc7c7017a475e441ae019b3f8d8855b3a900/include/freevnc/ard.h#L383-L393
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdLookupEvent {
    pub x: u16,
    pub y: u16,
}

impl_pdu_pod!(ArdLookupEvent);

impl ClientPdu for ArdLookupEvent {}

impl StaticHint for ArdLookupEvent {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdLookupEvent;
}

impl TypeTag for ArdLookupEvent {
    const MESSAGE_TYPE: u8 = ARD_MSG_GESTURE_EVENT_ID;
}

impl BodyFindLength for ArdLookupEvent {
    const BODY_FIXED_PART_SIZE: usize =
        1 /* padding */ + 2 /* size */ + 2 /* version */ + 2 /* type */ + 2 /* x */ + 2 /* y */;

    fn find_body_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::BODY_FIXED_PART_SIZE))
    }
}

impl<'de> DecodeBody<'de> for ArdLookupEvent {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let _size = src.read_u16();
        let _version = src.read_u16();
        let _type = src.read_u16();

        Ok(Self {
            x: src.read_u16(),
            y: src.read_u16(),
        })
    }
}

impl EncodeBody for ArdLookupEvent {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        Padding::<1>::write(dst);
        dst.write_u16(8);
        dst.write_u16(1);
        dst.write_u16(ARD_GESTURE_EVENT_LOOKUP_ID);
        dst.write_u16(self.x);
        dst.write_u16(self.y);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

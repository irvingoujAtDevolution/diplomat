use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, Padding, ReadCursor, StaticHint, StaticName as _,
    TypeTag, VncSlice, WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size,
    impl_pdu_borrowing,
};

#[derive(Debug)]
pub struct ArdServerDragEventPduHint;

impl Hint for ArdServerDragEventPduHint {
    fn as_str(&self) -> &'static str {
        "ArdServerDragEvent"
    }
}

/// ARD-specific message for mouse drag events
///
/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/996306be260ae6bbd59156d2ac2a17fc05613cea/include/freevnc/ard.h#L537-L548
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdServerDragEvent<'a> {
    pub reserved: u16,
    pub session_id: u32,
    pub reserved2: u32,
    pub data: VncSlice<'a>,
}

impl StaticHint for ArdServerDragEvent<'_> {
    const HINT: &'static dyn Hint = &ArdServerDragEventPduHint;
}

impl TypeTag for ArdServerDragEvent<'_> {
    const MESSAGE_TYPE: u8 = 32;
}

impl BodyFindLength for ArdServerDragEvent<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* reserved */ + 4 /* session-id */ + 4 /* reserved-2 */ + 4 /* data size*/;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _padding = src.read_u8();
        let _reserved = src.read_u16();
        let _session_id = src.read_u32();
        let _reserved2 = src.read_u32();
        let data_size: usize = cast_length!(src.read_u32(), "data length")?;

        let Some(body_length) = Self::BODY_FIXED_PART_SIZE.checked_add(data_size) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "body_length",
            });
        };

        Ok(Some(body_length))
    }
}

impl<'de> DecodeBody<'de> for ArdServerDragEvent<'de> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        let reserved = src.read_u16();
        let session_id = src.read_u32();
        let reserved2 = src.read_u32();
        let data_length = cast_length!(src.read_u32(), "data length")?;

        ensure_size!(in: src, size: data_length);

        let data = src.read_slice(data_length);

        Ok(Self {
            reserved,
            session_id,
            reserved2,
            data: VncSlice::from_slice(data),
        })
    }
}

impl EncodeBody for ArdServerDragEvent<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(self.reserved);
        dst.write_u32(self.session_id);
        dst.write_u32(self.reserved2);
        dst.write_u32(cast_length!(self.data.len(), "data length")?);
        dst.write_slice(self.data.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.data.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl_pdu_borrowing!(ArdServerDragEvent, OwnedArdServerDragEvent);

impl IntoOwned for ArdServerDragEvent<'_> {
    type Owned = OwnedArdServerDragEvent;

    fn into_owned(self) -> Self::Owned {
        ArdServerDragEvent {
            reserved: self.reserved,
            session_id: self.session_id,
            reserved2: self.reserved2,
            data: self.data.into_owned(),
        }
    }
}

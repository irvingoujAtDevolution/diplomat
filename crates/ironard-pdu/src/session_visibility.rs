use ironvnc_core::{
    BodyFindLength, ClientPdu, DecodeBody, EncodeBody, Error, Hint, IntoOwned, Padding, ReadCursor, StaticHint,
    StaticName as _, TypeTag, VncSlice, WriteCursor, cast_length, check_body_fixed_part_size,
    ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::ArdClientPduHint;

/// Controls whether the local ARD session is visible to its user.
///
/// This message is not documented anywhere and has been [reversed in FreeVNC][source].
///
/// [Source]: https://github.com/Devolutions/freevnc/blob/b271cc7c7017a475e441ae019b3f8d8855b3a900/include/freevnc/ard.h#L178-L186
#[derive(Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdSessionVisibility<'a> {
    pub show: bool,
    pub text: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdSessionVisibility, OwnedArdSessionVisibility);

impl ClientPdu for ArdSessionVisibility<'_> {}

impl StaticHint for ArdSessionVisibility<'_> {
    const HINT: &'static dyn Hint = &ArdClientPduHint::ArdSessionVisibility;
}

impl TypeTag for ArdSessionVisibility<'_> {
    const MESSAGE_TYPE: u8 = 12;
}

impl BodyFindLength for ArdSessionVisibility<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* show */ + 2 /* text length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);
        let _show = src.read_u16();
        let text_length: usize = cast_length!(src.read_u16(), "text length")?;

        let Some(body_length) = Self::BODY_FIXED_PART_SIZE.checked_add(text_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "body_length",
            });
        };

        Ok(Some(body_length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for ArdSessionVisibility<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let show = src.read_u16() != 0;
        let text_length = cast_length!(src.read_u16(), "text length")?;
        ensure_size!(in: src, size: text_length);

        Ok(Self {
            show,
            text: VncSlice::from_slice(src.read_slice(text_length)),
        })
    }
}

impl EncodeBody for ArdSessionVisibility<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);
        dst.write_u16(u16::from(self.show));
        dst.write_u16(cast_length!(self.text.len(), "text length")?);
        dst.write_slice(self.text.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.text.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for ArdSessionVisibility<'_> {
    type Owned = OwnedArdSessionVisibility;

    fn into_owned(self) -> Self::Owned {
        OwnedArdSessionVisibility {
            show: self.show,
            text: self.text.into_owned(),
        }
    }
}

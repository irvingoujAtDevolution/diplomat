use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, FindLength, Hint, IntoOwned, PixelFormat, ReadCursor, StaticHint,
    StaticName as _, VncStr, WriteCursor, cast_length, check_size, decode_string, encode_string, ensure_size,
    impl_pdu_borrowing,
};

#[derive(Debug, Copy, Clone)]
pub struct DesktopNameHint;

impl Hint for DesktopNameHint {
    fn as_str(&self) -> &'static str {
        "DesktopName"
    }
}

/// A client which requests the [DesktopName] pseudo-encoding is declaring that it is capable of coping with a change of the desktop name.
///
/// The server changes the desktop name by sending a pseudo-rectangle with the [DesktopName] pseudo-encoding in an update.
/// The pseudo-rectangle's x-position, y-position, width, and height must be zero.
/// After the rectangle header, a string with the new name follows.
///
/// [DesktopName]: https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#7712desktopname-pseudo-encoding
#[derive(Debug, PartialEq, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DesktopName<'a> {
    pub name: VncStr<'a>,
}

impl_pdu_borrowing!(DesktopName, OwnedDesktopName);

impl IntoOwned for DesktopName<'_> {
    type Owned = OwnedDesktopName;

    fn into_owned(self) -> Self::Owned {
        OwnedDesktopName {
            name: self.name.into_owned(),
        }
    }
}

impl StaticHint for DesktopName<'_> {
    const HINT: &'static dyn Hint = &DesktopNameHint;
}

impl FindLength for DesktopName<'_> {
    const FIXED_PART_SIZE: usize = 4 /* name length */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut src = ReadCursor::new(bytes);

        check_size!(in: src, size: 4);

        let name_length: usize = cast_length!(src.read_u32(), "DesktopName", "Name length")?;

        let Some(frame_length) = Self::FIXED_PART_SIZE.checked_add(name_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame_length",
            });
        };

        Ok(Some(frame_length))
    }
}

impl<'de> Decode<'de> for DesktopName<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        Ok(Self {
            name: decode_string!(src, "name"),
        })
    }
}

impl Encode for DesktopName<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        encode_string!(dst, self.name, "name");

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let out = Self::FIXED_PART_SIZE.saturating_add(self.name.len());
        debug_assert_ne!(out, usize::MAX);
        out
    }
}

impl Encoding for DesktopName<'_> {
    const ID: EncodingId = EncodingId::DESKTOP_NAME;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        DesktopName::find_frame_length(bytes)
    }
}

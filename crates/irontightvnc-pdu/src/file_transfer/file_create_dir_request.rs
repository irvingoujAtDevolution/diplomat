use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, Padding, ReadCursor, StaticHint, TypeTag, VncStr,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::TightFileTransferHint;
use crate::file_transfer::MAX_PATH;

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _client_ to _server_ message that requests the server to create a specified directory.
///
/// ```с
/// typedef struct _rfbFileCreateDirRequestMsg {
///     CARD8 type;
///     CARD8 unused;
///     CARD16 dNameLen;
///     /* Followed by dName[dNameLen] */
/// } rfbFileCreateDirRequestMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L1222-L1227
#[derive(Debug, Clone, PartialEq)]
pub struct FileCreateDirRequest<'a> {
    dirname: VncStr<'a>,
}

impl<'a> FileCreateDirRequest<'a> {
    pub fn new(dirname: VncStr<'a>) -> Result<Self, Error> {
        if dirname.len() > MAX_PATH {
            return Err(Error::InvalidMessage {
                name: "FileCreateDirRequest",
                field: "dirname",
                reason: "dirname size is greater than 255 bytes",
            });
        }

        Ok(FileCreateDirRequest { dirname })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileCreateDirRequest<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        FileCreateDirRequest::new(u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileCreateDirRequest<'_> {
    const MESSAGE_TYPE: u8 = 136;
}

impl StaticHint for FileCreateDirRequest<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileCreateDirRequest;
}

impl BodyFindLength for FileCreateDirRequest<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* dirname size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);
        let dirname_size = usize::from(src.read_u16());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`dirname_size` max value is u16::MAX. \
        if we add it to `Self::BODY_FIXED_PART_SIZE`, it can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + dirname_size))
    }
}

impl EncodeBody for FileCreateDirRequest<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);
        dst.write_u16(cast_length!(self.dirname.len(), "dirname size")?);
        dst.write_slice(self.dirname.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.dirname.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileCreateDirRequest<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let dirname_size = cast_length!(src.read_u16(), "dirname size")?;

        ensure_size!(in: src, size: dirname_size);

        Ok(FileCreateDirRequest {
            dirname: VncStr::from_slice(src.read_slice(dirname_size)),
        })
    }
}

impl IntoOwned for FileCreateDirRequest<'_> {
    type Owned = OwnedFileCreateDirRequest;

    fn into_owned(self) -> Self::Owned {
        FileCreateDirRequest {
            dirname: self.dirname.into_owned(),
        }
    }
}

impl_pdu_borrowing!(FileCreateDirRequest, OwnedFileCreateDirRequest);

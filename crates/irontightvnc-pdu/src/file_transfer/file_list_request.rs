use bitflags::bitflags;
use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, ReadCursor, StaticHint, TypeTag, VncStr,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::file_transfer::{MAX_PATH, TightFileTransferHint};

bitflags! {
    #[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct TightFileListFlags: u8 {
        const ERROR = 0x80;
        const SHOW_ONLY_DIRS = 0x10;

        const _ = !0;
    }
}

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _client_ to _server_ message that requests the content of the specified location on the server side.
///
/// ```с
/// typedef struct _rfbFileListRequestMsg {
///     CARD8 type;
///     CARD8 flags;
///     CARD16 dirNameSize;
///     /* Followed by char Dirname[dirNameSize] */
/// } rfbFileListRequestMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L1139-L1144
#[derive(Debug, Clone, PartialEq)]
pub struct FileListRequest<'a> {
    flags: TightFileListFlags,
    dirname: VncStr<'a>,
}

impl<'a> FileListRequest<'a> {
    pub fn new(flags: TightFileListFlags, dirname: VncStr<'a>) -> Result<Self, Error> {
        if dirname.len() > MAX_PATH {
            return Err(Error::InvalidMessage {
                name: "FileListRequest",
                field: "dirname",
                reason: "dirname size is greater than 255 bytes",
            });
        }

        Ok(FileListRequest { flags, dirname })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileListRequest<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        FileListRequest::new(u.arbitrary()?, u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileListRequest<'_> {
    const MESSAGE_TYPE: u8 = 130;
}

impl StaticHint for FileListRequest<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileListRequest;
}

impl BodyFindLength for FileListRequest<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* flags */ + 2 /* dirname size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _flags = src.read_u8();
        let dirname_size = usize::from(src.read_u16());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`dirname_size` max value is u16::MAX. \
        if we add it to `Self::BODY_FIXED_PART_SIZE`, it can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + dirname_size))
    }
}

impl EncodeBody for FileListRequest<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.flags.bits());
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

impl<'a, 'de: 'a> DecodeBody<'de> for FileListRequest<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let flags = TightFileListFlags::from_bits_retain(src.read_u8());
        let dirname_size = cast_length!(src.read_u16(), "dirname size")?;

        ensure_size!(in: src, size: dirname_size);

        let dirname = src.read_slice(dirname_size);

        Ok(FileListRequest {
            flags,
            dirname: VncStr::from_slice(dirname),
        })
    }
}

impl IntoOwned for FileListRequest<'_> {
    type Owned = OwnedFileListRequest;

    fn into_owned(self) -> Self::Owned {
        FileListRequest {
            flags: self.flags,
            dirname: self.dirname.into_owned(),
        }
    }
}

impl_pdu_borrowing!(FileListRequest, OwnedFileListRequest);

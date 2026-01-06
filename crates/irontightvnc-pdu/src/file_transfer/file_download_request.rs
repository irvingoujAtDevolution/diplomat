use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, ReadCursor, StaticHint, TypeTag, VncStr,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::TightFileTransferHint;
use crate::file_transfer::MAX_PATH;

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _client_ to _server_ message that requests the download of the specified file from the server.
///
/// ```с
/// typedef struct _rfbFileDownloadRequestMsg {
///     CARD8 type;
///     CARD8 compressedLevel;
///     CARD16 fNameSize;
///     CARD32 position;
///     /* Followed by char Filename[fNameSize] */
/// } rfbFileDownloadRequestMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L1152-L1158
#[derive(Debug, Clone, PartialEq)]
pub struct FileDownloadRequest<'a> {
    compressed_level: u8,
    position: u32,
    filename: VncStr<'a>,
}

impl<'a> FileDownloadRequest<'a> {
    pub fn new(compressed_level: u8, position: u32, filename: VncStr<'a>) -> Result<Self, Error> {
        if filename.len() > MAX_PATH {
            return Err(Error::InvalidMessage {
                name: "FileDownloadRequest",
                field: "filename",
                reason: "filename size is greater than 255 bytes",
            });
        }

        Ok(FileDownloadRequest {
            compressed_level,
            position,
            filename,
        })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileDownloadRequest<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        FileDownloadRequest::new(u.arbitrary()?, u.arbitrary()?, u.arbitrary()?)
            .map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileDownloadRequest<'_> {
    const MESSAGE_TYPE: u8 = 131;
}

impl StaticHint for FileDownloadRequest<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileDownloadRequest;
}

impl BodyFindLength for FileDownloadRequest<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* compressed level */ + 2 /* filename size */ + 4 /* position */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _compressed_level = src.read_u8();
        let filename_size = usize::from(src.read_u16());
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`filename_size` max value is u16::MAX. \
        if we add it to `Self::BODY_FIXED_PART_SIZE`, it can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + filename_size))
    }
}

impl EncodeBody for FileDownloadRequest<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.compressed_level);
        dst.write_u16(cast_length!(self.filename.len(), "filename size")?);
        dst.write_u32(self.position);
        dst.write_slice(self.filename.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.filename.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileDownloadRequest<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let compressed_level = src.read_u8();
        let filename_size = cast_length!(src.read_u16(), "filename size")?;
        let position = src.read_u32();

        ensure_size!(in: src, size: filename_size);

        let filename = src.read_slice(filename_size);

        Ok(FileDownloadRequest {
            compressed_level,
            position,
            filename: VncStr::from_slice(filename),
        })
    }
}

impl IntoOwned for FileDownloadRequest<'_> {
    type Owned = OwnedFileDownloadRequest;

    fn into_owned(self) -> Self::Owned {
        FileDownloadRequest {
            filename: self.filename.into_owned(),
            ..self
        }
    }
}

impl_pdu_borrowing!(FileDownloadRequest, OwnedFileDownloadRequest);

use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, Padding, ReadCursor, StaticHint, TypeTag, VncStr,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::TightFileTransferHint;

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _server_ to _client_ message that notifies the client that an error occurred while downloading file.
///
/// ```с
/// typedef struct _rfbFileDownloadFailedMsg {
///     CARD8 type;
///     CARD8 unused;
///     CARD16 reasonLen;
///    /* Followed by reason[reasonLen] */
/// } rfbFileDownloadFailedMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L955-L960
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileDownloadFailed<'a> {
    pub reason: VncStr<'a>,
}

impl TypeTag for FileDownloadFailed<'_> {
    const MESSAGE_TYPE: u8 = 133;
}

impl StaticHint for FileDownloadFailed<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileDownloadFailed;
}

impl BodyFindLength for FileDownloadFailed<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* reason size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        Padding::<1>::read(&mut src);

        let reason_size = usize::from(src.read_u16());
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`reason_size` max value is u16::MAX. \
        if we add it to `Self::BODY_FIXED_PART_SIZE`, it can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + reason_size))
    }
}

impl EncodeBody for FileDownloadFailed<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);
        dst.write_u16(cast_length!(self.reason.len(), "reason size")?);
        dst.write_slice(self.reason.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(self.reason.len());
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileDownloadFailed<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let reason_size = cast_length!(src.read_u16(), "reason size")?;

        ensure_size!(in: src, size: reason_size);

        let reason = src.read_slice(reason_size);

        Ok(FileDownloadFailed {
            reason: VncStr::from_slice(reason),
        })
    }
}

impl IntoOwned for FileDownloadFailed<'_> {
    type Owned = OwnedFileDownloadFailed;

    fn into_owned(self) -> Self::Owned {
        FileDownloadFailed {
            reason: self.reason.into_owned(),
        }
    }
}

impl_pdu_borrowing!(FileDownloadFailed, OwnedFileDownloadFailed);

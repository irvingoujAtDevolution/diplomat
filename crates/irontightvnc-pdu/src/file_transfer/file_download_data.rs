use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, ReadCursor, StaticHint, TypeTag, VncSlice,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::{FileData, ModTime, TightFileTransferHint};

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _server_ to _client_ message that sends the downloading file data to the client.
///
/// ```с
/// typedef struct _rfbFileDownloadDataMsg {
///     CARD8 type;
///     CARD8 compressLevel;
///     CARD16 realSize;
///     CARD16 compressedSize;
///     /* Followed by File[copressedSize],
///        but if (realSize = compressedSize = 0) followed by CARD32 modTime  */
/// } rfbFileDownloadDataMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L926-L933
#[derive(Debug, Clone, PartialEq)]
pub struct FileDownloadData<'a> {
    compress_level: u8,
    real_size: u16,
    file_data: FileData<'a>,
}

impl<'a> FileDownloadData<'a> {
    /// # Errors
    ///
    /// Returns an error in case the `file_data` is `FileData::FileContent` and length of the content is greater than `u16::MAX`.
    pub fn new(compress_level: u8, file_data: FileData<'a>) -> Result<Self, Error> {
        let real_size = match &file_data {
            FileData::FileContent(data) => cast_length!(data.len(), "compress file data size")?,
            FileData::ModTime(_) => 0,
        };

        Ok(Self {
            compress_level,
            real_size,
            file_data,
        })
    }

    pub fn file_data(&self) -> &FileData<'_> {
        &self.file_data
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileDownloadData<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        FileDownloadData::new(u.arbitrary()?, u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileDownloadData<'_> {
    const MESSAGE_TYPE: u8 = 131;
}

impl StaticHint for FileDownloadData<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileDownloadData;
}

impl BodyFindLength for FileDownloadData<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* compress level */ + 2 /* real size */ + 2 /* compressed size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _compressed_level = src.read_u8();
        let real_size = src.read_u16();
        let compressed_size = src.read_u16();

        let file_data_size = if real_size == compressed_size && compressed_size == 0 {
            ModTime::SIZE
        } else {
            usize::from(compressed_size)
        };
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`file_data_size` max value is u16::MAX. \
        if we add it to `Self::BODY_FIXED_PART_SIZE`, it can't overflow usize"
        )]
        Ok(Some(Self::BODY_FIXED_PART_SIZE + file_data_size))
    }
}

impl EncodeBody for FileDownloadData<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.compress_level);
        dst.write_u16(self.real_size);

        match &self.file_data {
            FileData::FileContent(data) => {
                dst.write_u16(cast_length!(data.len(), "compressed file data size")?);
                dst.write_slice(data.as_bytes());
            }
            FileData::ModTime(mod_time) => {
                // Compressed size is 0 when the message with mod time is sent.
                dst.write_u16(0);
                // The TightVNC server sends the `mod time` in LE byte order.
                dst.write_u32_le(mod_time.0);
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE.saturating_add(match &self.file_data {
            FileData::FileContent(data) => data.len(),
            FileData::ModTime(_) => ModTime::SIZE,
        });
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileDownloadData<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let compress_level = src.read_u8();
        let real_size: usize = cast_length!(src.read_u16(), "real file data size")?;
        let compressed_size = cast_length!(src.read_u16(), "compressed file data size")?;

        let file_data = if real_size == compressed_size && compressed_size == 0 {
            ensure_size!(in: src, size: ModTime::SIZE);
            // The TightVNC server sends the `mod time` in LE byte order.
            FileData::ModTime(ModTime(src.read_u32_le()))
        } else {
            ensure_size!(in: src, size: compressed_size);
            FileData::FileContent(VncSlice::from_slice(src.read_slice(compressed_size)))
        };

        Ok(FileDownloadData {
            compress_level,
            real_size: cast_length!(real_size, "real file data size")?,
            file_data,
        })
    }
}

impl IntoOwned for FileDownloadData<'_> {
    type Owned = OwnedFileDownloadData;

    fn into_owned(self) -> Self::Owned {
        FileDownloadData {
            file_data: self.file_data.into_owned(),
            ..self
        }
    }
}

impl_pdu_borrowing!(FileDownloadData, OwnedFileDownloadData);

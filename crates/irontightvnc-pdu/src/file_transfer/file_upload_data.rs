use ironvnc_core::{
    cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing,
    BodyFindLength, DecodeBody, EncodeBody, Error, Hint, IntoOwned, ReadCursor, StaticHint, TypeTag, VncSlice,
    WriteCursor,
};

use crate::TightFileTransferHint;

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ModTime(pub u32);

impl ModTime {
    const SIZE: usize = 4;
}

#[derive(Debug, Clone, PartialEq)]
pub enum FileData<'a> {
    FileContent(VncSlice<'a>),
    ModTime(ModTime),
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileData<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(2)? {
            0 => {
                let data_size = u.int_in_range(1..=usize::MAX)?;
                Ok(FileData::FileContent(VncSlice::from(u.bytes(data_size)?)))
            }
            1 => Ok(FileData::ModTime(u.arbitrary()?)),
            _ => unreachable!(),
        }
    }
}

impl IntoOwned for FileData<'_> {
    type Owned = FileData<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            FileData::FileContent(data) => FileData::FileContent(data.into_owned()),
            FileData::ModTime(mod_time) => FileData::ModTime(mod_time),
        }
    }
}

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This is _client_ to _server_ message that sends the specified file data portion to the server.
///
/// ```not_rust
/// typedef struct _rfbFileUploadDataMsg {
///     CARD8 type;
///     CARD8 compressedLevel;
///     CARD16 realSize;
///     CARD16 compressedSize;
///     /* Followed by File[compressedSize],
///        but if (realSize = compressedSize = 0) followed by CARD32 modTime  */
/// } rfbFileUploadDataMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L1181-L1188
#[derive(Debug, Clone, PartialEq)]
pub struct FileUploadData<'a> {
    compressed_level: u8,
    real_size: u16,
    file_data: FileData<'a>,
}

impl<'a> FileUploadData<'a> {
    pub fn new(compressed_level: u8, file_data: FileData<'a>) -> Result<Self, Error> {
        let real_size = match &file_data {
            FileData::FileContent(data) => cast_length!(data.len(), "compressed file data size")?,
            FileData::ModTime(_) => 0,
        };

        Ok(Self {
            compressed_level,
            real_size,
            file_data,
        })
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileUploadData<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        FileUploadData::new(u.arbitrary()?, u.arbitrary()?).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileUploadData<'_> {
    const MESSAGE_TYPE: u8 = 133;
}

impl StaticHint for FileUploadData<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileUploadData;
}

impl BodyFindLength for FileUploadData<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* compressed level */ + 2 /* real size */ + 2 /* compressed size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _compressed_level = src.read_u8();
        let real_size: usize = cast_length!(src.read_u16(), "real file data size")?;
        let compressed_size = cast_length!(src.read_u16(), "compressed file data size")?;

        let file_data_size = if real_size == compressed_size && compressed_size == 0 {
            ModTime::SIZE
        } else {
            compressed_size
        };

        Ok(Some(Self::BODY_FIXED_PART_SIZE + file_data_size))
    }
}

impl EncodeBody for FileUploadData<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.compressed_level);
        dst.write_u16(self.real_size);

        match &self.file_data {
            FileData::FileContent(data) => {
                dst.write_u16(cast_length!(data.len(), "compressed file data size")?);
                dst.write_slice(data.as_bytes());
            }
            FileData::ModTime(mod_time) => {
                // Compressed size is 0 when the message with mod time is sent.
                dst.write_u16(0);
                dst.write_u32(mod_time.0);
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
            + match &self.file_data {
                FileData::FileContent(data) => data.len(),
                FileData::ModTime(_) => ModTime::SIZE,
            }
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileUploadData<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let compressed_level = src.read_u8();
        let real_size: usize = cast_length!(src.read_u16(), "real file data size")?;
        let compressed_size = cast_length!(src.read_u16(), "compressed file data size")?;

        let file_data = if real_size == compressed_size && compressed_size == 0 {
            ensure_size!(in: src, size: ModTime::SIZE);
            FileData::ModTime(ModTime(src.read_u32()))
        } else {
            ensure_size!(in: src, size: compressed_size);
            FileData::FileContent(VncSlice::from_slice(src.read_slice(compressed_size)))
        };

        Ok(FileUploadData {
            compressed_level,
            real_size: cast_length!(real_size, "real file data size")?,
            file_data,
        })
    }
}

impl IntoOwned for FileUploadData<'_> {
    type Owned = OwnedFileUploadData;

    fn into_owned(self) -> Self::Owned {
        FileUploadData {
            file_data: self.file_data.into_owned(),
            ..self
        }
    }
}

impl_pdu_borrowing!(FileUploadData, OwnedFileUploadData);

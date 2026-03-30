use ironvnc_core::{
    BodyFindLength, Decode, DecodeBody, Encode, EncodeBody, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint,
    TypeTag, VncStr, WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size,
    ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod,
};

use crate::TightFileTransferHint;
use crate::file_transfer::file_list_request::TightFileListFlags;

/// Tight file transfer structure extracted from [TightVNC Server source code][Source]
///
/// This structure contains the file's size and data.
///
/// ```c
/// typedef struct tagFTSIZEDATA
/// {
///     unsigned int size;
///     unsigned int data;
/// } FTSIZEDATA;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/winvnc/FileTransferItemInfo.h#L38-L42
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SizeData {
    pub size: u32,
    pub data: u32,
}

impl StaticHint for SizeData {
    const HINT: &'static dyn Hint = &SizeDataHint;
}

impl FindLength for SizeData {
    const FIXED_PART_SIZE: usize = 4 /* size */ + 4 /* data */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for SizeData {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u32(self.size);
        dst.write_u32(self.data);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for SizeData {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(SizeData {
            size: src.read_u32(),
            data: src.read_u32(),
        })
    }
}

impl_pdu_pod!(SizeData);

#[derive(Debug)]
struct SizeDataHint;

impl Hint for SizeDataHint {
    fn as_str(&self) -> &'static str {
        "SizeData"
    }
}

/// Tight file transfer message extracted from [TightVNC Server source code][Source]
///
/// This message is server response to the [`FileListRequest`](crate::FileListRequest) message.
/// It contains information about the content of the requested location on the server.
///
/// ```c
/// typedef struct _rfbFileListDataMsg {
///     CARD8 type;
///     CARD8 flags;
///     CARD16 numFiles;
///     CARD16 dataSize;
///     CARD16 compressedSize;
///     /* Followed by SizeData[numFiles] */
///     /* Followed by Filenames[compressedSize] */
/// } rfbFileListDataMsg;
/// ```
///
/// [Source]: https://github.com/TurboVNC/tightvnc/blob/a235bae328c12fd1c3aed6f3f034a37a6ffbbd22/vnc_winsrc/rfb/rfbproto.h#L910-L918
#[derive(Debug, Clone, PartialEq)]
pub struct FileListData<'a> {
    flags: TightFileListFlags,
    data_size: u16,
    size_data: Vec<SizeData>,
    filenames: Vec<VncStr<'a>>,
}

impl<'a> FileListData<'a> {
    /// # Errors
    ///
    /// Returns an error in case the total length of all `filenames` (with null-terminator) is greater than `u16::MAX`.
    pub fn new(flags: TightFileListFlags, size_data: Vec<SizeData>, filenames: Vec<VncStr<'a>>) -> Result<Self, Error> {
        Ok(Self {
            flags,
            data_size: cast_length!(filenames_summary_length(&filenames), "data size")?,
            size_data,
            filenames,
        })
    }

    pub fn flags(&self) -> TightFileListFlags {
        self.flags
    }

    pub fn size_data(&self) -> &[SizeData] {
        &self.size_data
    }

    pub fn filenames(&self) -> &[VncStr<'_>] {
        &self.filenames
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileListData<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let num_files = u.arbitrary_len::<SizeData>()?;

        let mut size_data = Vec::with_capacity(num_files);
        for _ in 0..num_files {
            size_data.push(u.arbitrary::<SizeData>()?);
        }

        let mut filenames = Vec::with_capacity(num_files);
        for _ in 0..num_files {
            let bytes = <Vec<u8>>::arbitrary(u)?;
            let filename = bytes.into_iter().filter(|&c| c != b'\0').collect();
            filenames.push(VncStr::from_bytes(filename));
        }

        FileListData::new(u.arbitrary()?, size_data, filenames).map_err(|_| arbitrary::Error::IncorrectFormat)
    }
}

impl TypeTag for FileListData<'_> {
    const MESSAGE_TYPE: u8 = 130;
}

impl StaticHint for FileListData<'_> {
    const HINT: &'static dyn Hint = &TightFileTransferHint::FileListData;
}

impl BodyFindLength for FileListData<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* flags */ + 2 /* num files */ + 2 /* data size */ + 2 /* compressed size */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let _flags = src.read_u8();
        let num_files = usize::from(src.read_u16());
        let _data_size = src.read_u16();
        let compressed_size = usize::from(src.read_u16());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`body_length` max value is 589_822 (7 + 4 * u16::MAX + u16::MAX). It can't overflow usize"
        )]
        let body_length = Self::BODY_FIXED_PART_SIZE + SizeData::FIXED_PART_SIZE * num_files + compressed_size;
        Ok(Some(body_length))
    }
}

impl EncodeBody for FileListData<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(self.flags.bits());
        dst.write_u16(cast_length!(self.size_data.len(), "num files")?);
        dst.write_u16(self.data_size);
        dst.write_u16(cast_length!(
            filenames_summary_length(&self.filenames),
            "filenames summary length"
        )?);

        for size_data in &self.size_data {
            size_data.encode_cursor(dst)?
        }

        for filename in &self.filenames {
            dst.write_slice(filename);
            // Add a terminating null character
            dst.write_u8(0)
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        let body_length = Self::BODY_FIXED_PART_SIZE
            .saturating_add(SizeData::FIXED_PART_SIZE.saturating_mul(self.size_data.len()))
            .saturating_add(filenames_summary_length(&self.filenames));
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for FileListData<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let flags = TightFileListFlags::from_bits_retain(src.read_u8());
        let num_files = src.read_u16();
        let data_size = src.read_u16();
        let compressed_size = cast_length!(src.read_u16(), "compressed size")?;

        let mut size_data = Vec::with_capacity(cast_length!(num_files, "num files")?);
        for _ in 0..num_files {
            size_data.push(SizeData::decode_cursor(src)?)
        }

        ensure_size!(in: src, size: compressed_size);

        let mut filenames: Vec<_> = src
            .read_slice(compressed_size)
            .split(|&c| c == b'\0')
            .map(VncStr::from_slice)
            .collect();

        // Since there is a separator at the end of each filename, the last element will be empty and must be popped out
        filenames.pop();

        Ok(FileListData {
            flags,
            data_size,
            size_data,
            filenames,
        })
    }
}

impl IntoOwned for FileListData<'_> {
    type Owned = OwnedFileListData;

    fn into_owned(self) -> Self::Owned {
        let mut filenames = Vec::with_capacity(self.filenames.len());
        for filename in self.filenames {
            filenames.push(filename.into_owned())
        }

        FileListData { filenames, ..self }
    }
}

impl_pdu_borrowing!(FileListData, OwnedFileListData);

fn filenames_summary_length(filenames: &[VncStr<'_>]) -> usize {
    // We need to add 1 byte to filename length for null-terminator
    filenames.iter().map(|filename| filename.len().saturating_add(1)).sum()
}

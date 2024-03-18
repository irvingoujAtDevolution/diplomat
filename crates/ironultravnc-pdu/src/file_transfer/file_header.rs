use ironvnc_core::{
    cast_int, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, Decode, Encode, Error,
    FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName, VncStr, WriteCursor,
};

use super::sub_header::UltraFileTransferSubHeader;
use crate::file_transfer::ContentParam;

const COMMA_BYTE: u8 = b',';

#[derive(Debug)]
struct FileHeaderHint;

impl Hint for FileHeaderHint {
    fn as_str(&self) -> &'static str {
        "FileHeader"
    }
}

/// The same as WinAPI's [_SYSTEMTIME_](Source).
///
/// [Source]: https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-systemtime
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

impl SystemTime {
    const FIXED_PART_SIZE: usize = 2 /* year */ + 2 /* month */ + 2 /* day_of_week */ + 2 /* day */ +
        2 /* hour */ + 2 /* minute */ + 2 /* second */ + 2 /* milliseconds */;
}

impl StaticName for SystemTime {
    const NAME: &'static str = "SystemTime";
}

impl<'de> Decode<'de> for SystemTime {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            year: src.read_u16(),
            month: src.read_u16(),
            day_of_week: src.read_u16(),
            day: src.read_u16(),
            hour: src.read_u16(),
            minute: src.read_u16(),
            second: src.read_u16(),
            milliseconds: src.read_u16(),
        })
    }
}

impl Encode for SystemTime {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16(self.year);
        dst.write_u16(self.month);
        dst.write_u16(self.day_of_week);
        dst.write_u16(self.day);
        dst.write_u16(self.hour);
        dst.write_u16(self.minute);
        dst.write_u16(self.second);
        dst.write_u16(self.milliseconds);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum FileStatus {
    /// File opened on the remote machine. The file timestamp might be present with the date and time of last modification.
    Opened { size: u64, timestamp: Option<SystemTime> },
    /// File could not be opened on the remote machine.
    Failed,
}

#[cfg(feature = "arbitrary")]
impl arbitrary::Arbitrary<'_> for FileStatus {
    fn arbitrary(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Self> {
        match u.choose_index(2)? {
            0 => {
                let size = u.arbitrary()?;

                // Note: FileStatus::Opened with the u64::MAX is not possible since size u64::MAX identifies FileStatus::Failed case.
                // We need to explicitly filter it out since it breaks encoding/decoding round trip in this case.
                if size == u64::MAX {
                    return Err(arbitrary::Error::IncorrectFormat);
                }

                let timestamp = u.arbitrary()?;

                Ok(FileStatus::Opened { size, timestamp })
            }
            1 => Ok(FileStatus::Failed),
            _ => unreachable!(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileHeader<'a> {
    pub name: VncStr<'a>,
    pub status: FileStatus,
}

impl StaticHint for FileHeader<'_> {
    const HINT: &'static dyn Hint = &FileHeaderHint;
}

impl_pdu_borrowing!(FileHeader, OwnedFileHeader);

impl FindLength for FileHeader<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE + 4 /* size high */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let Some(sub_header_length) = UltraFileTransferSubHeader::find_frame_length(bytes)? else {
            return Ok(None);
        };

        Ok(Some(sub_header_length + 4 /* size high */))
    }
}

impl<'a, 'de: 'a> Decode<'de> for FileHeader<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader {
            length, size: size_low, ..
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);
        let data = src.read_slice(length);

        ensure_size!(in: src, size: 4);
        let size_high = src.read_u32();

        let size = (u64::from(size_high) << u64::from(u32::BITS)) | u64::from(size_low);
        if size == u64::MAX {
            return Ok(Self {
                name: VncStr::from_slice(data),
                status: FileStatus::Failed,
            });
        }

        let timestamp_position = data.iter().position(|byte| *byte == COMMA_BYTE).unwrap_or(data.len());
        let (name, timestamp) = data.split_at(timestamp_position);

        let name = VncStr::from_slice(name);
        let timestamp = if !timestamp.is_empty() {
            Some(SystemTime::decode(&timestamp[1..])?)
        } else {
            None
        };

        Ok(Self {
            name,
            status: FileStatus::Opened { size, timestamp },
        })
    }
}

impl Encode for FileHeader<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let (additional_length, size_low, size_high) = match &self.status {
            FileStatus::Opened { timestamp, size } => {
                let mask = u64::from(u32::MAX);
                let size_high = cast_int!(((size & (mask << u32::BITS)) >> u32::BITS), "size high")?;
                let size_low = cast_int!((size & mask), "size low")?;

                let length = timestamp
                    .map(|_| SystemTime::FIXED_PART_SIZE + 1 /* coma */)
                    .unwrap_or(0);

                (length, size_low, size_high)
            }
            FileStatus::Failed => (0, u32::MAX, u32::MAX),
        };

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: size_low,
            length: self.name.len() + additional_length,
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.name.as_bytes());

        if let FileStatus::Opened {
            timestamp: Some(timestamp),
            ..
        } = &self.status
        {
            dst.write_u8(COMMA_BYTE);
            timestamp.encode_cursor(dst)?;
        }

        dst.write_u32(size_high);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
            + self.name.len()
            + match &self.status {
                FileStatus::Opened { timestamp: Some(_), .. } => {
                    SystemTime::FIXED_PART_SIZE + 1 /* coma */
                }
                FileStatus::Failed | FileStatus::Opened { timestamp: None, .. } => 0,
            }
    }
}

impl IntoOwned for FileHeader<'_> {
    type Owned = OwnedFileHeader;

    fn into_owned(self) -> Self::Owned {
        FileHeader {
            name: self.name.into_owned(),
            status: self.status,
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileHeader<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let name = u.arbitrary::<VncStr>()?;

        // Note: Name shouldn't contain a coma byte as otherwise decoder has no way to determinate
        // where the file timestamp starts.
        if name.as_bytes().contains(&COMMA_BYTE) {
            return Err(arbitrary::Error::IncorrectFormat);
        }

        Ok(Self {
            name,
            status: u.arbitrary()?,
        })
    }
}

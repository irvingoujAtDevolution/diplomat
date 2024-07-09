use core::str::FromStr;

use ironvnc_core::{
    cast_int, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod, Decode,
    Encode, Error, ErrorContext, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName, VncStr, WriteCursor,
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
    /// Available values range is different from [_SYSTEMTIME_](Source) and it's from 1601 to 9999.
    ///
    /// [Source]: https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-systemtime
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl SystemTime {
    // Extracted from UltraVNC's sprintf formatting string: "%2.2d/%2.2d/%4.4d %2.2d:%2.2d"
    // See https://github.com/ultravnc/UltraVNC/blob/7065ce4f39351b785a2a89f190fef09acc95bd81/vncviewer/FileTransfer.cpp#L2594-L2600.
    const FIXED_PART_SIZE: usize = 2 /* month */ + 1 /* backslash */ + 2 /* day */ + 1 /* backslash */ + 4 /* year */
        + 1 /* space */ + 2 /* hour */ + 1 /* colon */ + 2 /* minute */;

    fn validate_year(year: u16) -> Result<u16, Error> {
        const YEAR_LOW_BOUND: u16 = 1601;
        const YEAR_HIGH_BOUND: u16 = 9999;

        if !(YEAR_LOW_BOUND..=YEAR_HIGH_BOUND).contains(&year) {
            return Err(Error::Other {
                context: ErrorContext::new("year is out of valid range").with_reason(alloc::format!(
                    "Expected value within {YEAR_LOW_BOUND}..{YEAR_HIGH_BOUND} range but got {}",
                    year
                )),
            });
        }

        Ok(year)
    }

    fn validate_month(month: u8) -> Result<u8, Error> {
        const MONTH_LOW_BOUND: u8 = 1;
        const MONTH_HIGH_BOUND: u8 = 12;

        if !(MONTH_LOW_BOUND..=MONTH_HIGH_BOUND).contains(&month) {
            return Err(Error::Other {
                context: ErrorContext::new("month is out of valid range").with_reason(alloc::format!(
                    "Expected value within {MONTH_LOW_BOUND}..{MONTH_HIGH_BOUND} range but got {}",
                    month
                )),
            });
        }

        Ok(month)
    }

    fn validate_day(day: u8) -> Result<u8, Error> {
        const DAY_LOW_BOUND: u8 = 1;
        const DAY_HIGH_BOUND: u8 = 31;

        if !(DAY_LOW_BOUND..=DAY_HIGH_BOUND).contains(&day) {
            return Err(Error::Other {
                context: ErrorContext::new("day is out of valid range").with_reason(alloc::format!(
                    "Expected value within {DAY_LOW_BOUND}..{DAY_HIGH_BOUND} range but got {}",
                    day
                )),
            });
        }

        Ok(day)
    }

    fn validate_hour(hour: u8) -> Result<u8, Error> {
        const HOUR_LOW_BOUND: u8 = 0;
        const HOUR_HIGH_BOUND: u8 = 23;

        if !(HOUR_LOW_BOUND..=HOUR_HIGH_BOUND).contains(&hour) {
            return Err(Error::Other {
                context: ErrorContext::new("hour is out of valid range").with_reason(alloc::format!(
                    "Expected value within {HOUR_LOW_BOUND}..{HOUR_HIGH_BOUND} range but got {}",
                    hour
                )),
            });
        }

        Ok(hour)
    }

    fn validate_minute(minute: u8) -> Result<u8, Error> {
        const MINUTE_LOW_BOUND: u8 = 0;
        const MINUTE_HIGH_BOUND: u8 = 59;

        if !(MINUTE_LOW_BOUND..=MINUTE_HIGH_BOUND).contains(&minute) {
            return Err(Error::Other {
                context: ErrorContext::new("minute is out of valid range").with_reason(alloc::format!(
                    "Expected value within {MINUTE_LOW_BOUND}..{MINUTE_HIGH_BOUND} range but got {}",
                    minute
                )),
            });
        }

        Ok(minute)
    }
}

impl StaticName for SystemTime {
    const NAME: &'static str = "SystemTime";
}

impl<'de> Decode<'de> for SystemTime {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        // The SystemTime is encoded as ASCII string without a null-terminator.
        // The format is "{month:02}/{day:02}/{year:04} {hour:02}:{minute:02}".
        // Ultra assumes it always takes 16 bytes.
        let payload = src.read_slice(Self::FIXED_PART_SIZE);

        let mut payload_next_field = 0;
        let month = read_field::<u16, u8>(&payload[payload_next_field..2], "month", &SystemTime::validate_month)?;
        payload_next_field += 2;

        payload_next_field += 1; // Skip backslash.

        let day = read_field::<u16, u8>(&payload[payload_next_field..][..2], "day", &SystemTime::validate_day)?;

        payload_next_field += 2;

        payload_next_field += 1; // Skip backslash.

        let year = read_field::<u32, u16>(&payload[payload_next_field..][..4], "year", &SystemTime::validate_year)?;
        payload_next_field += 4;

        payload_next_field += 1; // Skip white space.

        let hour = read_field::<u16, u8>(&payload[payload_next_field..][..2], "hour", &SystemTime::validate_hour)?;
        payload_next_field += 2;

        payload_next_field += 1; // Skip double dot.

        let minute = read_field::<u16, u8>(
            &payload[payload_next_field..][..2],
            "minute",
            &SystemTime::validate_minute,
        )?;

        return Ok(Self {
            year,
            month,
            day,
            hour,
            minute,
        });

        fn read_field<T: FromStr, B: TryFrom<T>>(
            slice: &[u8],
            field: &'static str,
            field_validator: &dyn Fn(B) -> Result<B, Error>,
        ) -> Result<B, Error> {
            let value = T::from_str(bytes_to_str(slice, field)?).map_err(|_| Error::InvalidMessage {
                name: SystemTime::NAME,
                field,
                reason: "invalid string",
            })?;

            return field_validator(cast_int!(value, SystemTime::NAME, field)?);

            fn bytes_to_str<'a>(slice: &'a [u8], field: &'static str) -> Result<&'a str, Error> {
                core::str::from_utf8(slice).map_err(|_| Error::InvalidMessage {
                    name: SystemTime::NAME,
                    field,
                    reason: "the field is not valid UTF8 string",
                })
            }
        }
    }
}

impl Encode for SystemTime {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        let year = Self::validate_year(self.year)?;
        let month = Self::validate_month(self.month)?;
        let day = Self::validate_day(self.day)?;
        let hour = Self::validate_hour(self.hour)?;
        let minute = Self::validate_minute(self.minute)?;

        let format = alloc::format!("{month:02}/{day:02}/{year:04} {hour:02}:{minute:02}",);
        dst.write_slice(format.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub enum FileStatus {
    /// File opened on the remote machine. The file timestamp might be present with the date and time of the last modification.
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
    pub path: VncStr<'a>,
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
                path: VncStr::from_slice(data),
                status: FileStatus::Failed,
            });
        }

        let timestamp_position = data.iter().position(|byte| *byte == COMMA_BYTE).unwrap_or(data.len());
        let (name, timestamp) = data.split_at(timestamp_position);

        let path = VncStr::from_slice(name);
        let timestamp = if !timestamp.is_empty() {
            Some(SystemTime::decode(&timestamp[1..])?)
        } else {
            None
        };

        Ok(Self {
            path,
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
            length: self.path.len() + additional_length,
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.path.as_bytes());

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
            + self.path.len()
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
            path: self.path.into_owned(),
            status: self.status,
        }
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for FileHeader<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let path = u.arbitrary::<VncStr>()?;

        // Note: Name shouldn't contain a coma byte as otherwise decoder has no way to determinate
        // where the file timestamp starts.
        if path.as_bytes().contains(&COMMA_BYTE) {
            return Err(arbitrary::Error::IncorrectFormat);
        }

        Ok(Self {
            path,
            status: u.arbitrary()?,
        })
    }
}

#[derive(Debug)]
pub struct FileHeaderResponseHint;

impl Hint for FileHeaderResponseHint {
    fn as_str(&self) -> &'static str {
        "FileHeaderResponse"
    }
}

/// Client have to send this message as a response to server's [FileHeader] message
/// with the information whether it accepts the file.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileHeaderResponse {
    file_size: u32,
}

impl FileHeaderResponse {
    /// Client accepts the file advertised by the server in [FileHeader] message .
    pub fn accept(file_size: u32) -> Result<Self, Error> {
        if file_size == u32::MAX {
            return Err(Error::Other {
                context: ErrorContext::new("file size can't be equal to u32::MAX since it's reserved value"),
            });
        }

        Ok(FileHeaderResponse { file_size })
    }

    /// Client rejects the file advertised by the server in [FileHeader] message.
    pub fn reject() -> Self {
        FileHeaderResponse {
            // 32::MAX means that client has failed to open the file.
            file_size: u32::MAX,
        }
    }
}

impl StaticHint for FileHeaderResponse {
    const HINT: &'static dyn Hint = &FileHeaderResponseHint;
}

impl_pdu_pod!(FileHeaderResponse);

impl FindLength for FileHeaderResponse {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'de> Decode<'de> for FileHeaderResponse {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader { size, length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);
        let _ = src.read_slice(length);

        Ok(Self { file_size: size })
    }
}

impl Encode for FileHeaderResponse {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: self.file_size,
            length: 0,
        }
        .encode_cursor(dst)?;

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

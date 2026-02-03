use alloc::vec::Vec;

use ironvnc_core::{
    Decode, Encode, Error, FindLength, IntoOwned, Padding, ReadCursor, StaticName, VncSlice, VncStr, WriteCursor,
    cast_int, cast_length, ensure_fixed_part_size, ensure_size,
};

use super::{ContentParam, UltraFileTransferSubHeader};

/// The fields meanings are the same as for [_WIN32_FIND_DATAA_][WIN32_FIND_DATAA].
///
/// [WIN32_FIND_DATAA]: https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-win32_find_dataa
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct FileData<'a> {
    pub attributes: u32,
    pub creation_time: u64,
    pub access_time: u64,
    pub write_time: u64,
    pub size: u64,
    pub name: VncStr<'a>,
}

impl StaticName for FileData<'_> {
    const NAME: &'static str = "FileData";
}

impl<'a> FileData<'a> {
    const FIXED_PART_SIZE: usize = 4 /* attributes */ + 8 /* creation_time */ + 8 /* access_time */ +
        8 /* write_time */ + 8 /* size */ + 4 /* dwReserved0 */ + 4 /* dwReserved1 */
         + 2 /* padding */;

    // Can't implement Decode trait since we need to pass length to find out the file name size.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is less than [`FileData::FIXED_PART_SIZE`].
    /// * `src` does not contain enough data to read the [`FileData`].
    pub fn decode_cursor(src: &mut ReadCursor<'a>, length: usize) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let name_length = length
            .checked_sub(FileData::FIXED_PART_SIZE)
            .ok_or(Error::InvalidMessage {
                name: Self::NAME,
                field: "data",
                reason: "data length is less than is expected to parse FileData",
            })?;

        // UltraVNC sends WIN32_FIND_DATA over the packet.
        // WIN32_FIND_DATA has its data as `DWORD`s and `FILETIME`s (2 `DWORD`s).
        // DWORD has to be read in LE.
        let attributes = src.read_u32_le();

        // `creation_time`, `access_time` and `write_time` are `FILETIME`s structures.
        // They come as pairs of low and high `u32`s.
        // See https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-filetime.
        let creation_time = src.read_u64_le_low_high();
        let access_time = src.read_u64_le_low_high();
        let write_time = src.read_u64_le_low_high();

        let size = src.read_u64_le_high_low();

        // Skip dwReserved0 amd dwReserved1.
        Padding::<8>::read(src);

        ensure_size!(in: src, size: name_length);
        let name = VncStr::from_slice(src.read_slice(name_length));

        // UltraVNC sends packet with length, that is calculated considering null-terminators for
        // cFileName and cAlternateFileName, but doesn't send them, so it's basically
        // left-overed trash from free space of cFileName field.
        Padding::<2>::read(src);

        Ok(FileData {
            attributes,
            creation_time,
            access_time,
            write_time,
            size,
            name,
        })
    }

    /// # Errors
    ///
    /// Returns an error if `src.len()` is less than [`FileData::FIXED_PART_SIZE`].
    pub fn decode(src: &'a [u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor, src.len())
    }
}

impl Encode for FileData<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32_le(self.attributes);
        dst.write_u64_le_low_high(self.creation_time);
        dst.write_u64_le_low_high(self.access_time);
        dst.write_u64_le_low_high(self.write_time);

        dst.write_u64_le_high_low(self.size);

        // Write dwReserved0 and dwReserved1.
        Padding::<8>::write(dst);

        dst.write_slice(self.name.as_bytes());

        Padding::<2>::write(dst);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = FileData::FIXED_PART_SIZE.saturating_add(self.name.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for FileData<'_> {
    type Owned = FileData<'static>;

    fn into_owned(self) -> Self::Owned {
        FileData {
            attributes: self.attributes,
            creation_time: self.creation_time,
            access_time: self.access_time,
            write_time: self.write_time,
            size: self.size,
            name: self.name.into_owned(),
        }
    }
}

impl FileData<'_> {
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 16;

    pub fn is_dir(&self) -> bool {
        (self.attributes & Self::FILE_ATTRIBUTE_DIRECTORY) == Self::FILE_ATTRIBUTE_DIRECTORY
    }
}

#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum DriveType {
    Fixed,
    Removable,
    CdRom,
    Remote,
}

#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Drive {
    pub letter: char,
    pub drive_type: DriveType,
}

impl Drive {
    const FIXED_PART_SIZE: usize = 1 /* letter */ + 1 /* colon */ + 1 /* drive type */ + 1 /* NULL */;

    const DRIVE_FIXED: char = 'l';
    const DRIVE_REMOVABLE: char = 'f';
    const DRIVE_CDROM: char = 'c';
    const DRIVE_REMOTE: char = 'n';
}

impl StaticName for Drive {
    const NAME: &'static str = "Drive";
}

impl<'de> Decode<'de> for Drive {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        // Format is "C:t<NULL>" where
        // 'C' - the drive letter
        // 't' - the drive type char
        ensure_fixed_part_size!(in: src);

        let letter = char::from(src.read_u8());

        let _colon = src.read_u8();

        let drive_type = match char::from(src.read_u8()) {
            Self::DRIVE_FIXED => DriveType::Fixed,
            Self::DRIVE_REMOVABLE => DriveType::Removable,
            Self::DRIVE_CDROM => DriveType::CdRom,
            Self::DRIVE_REMOTE => DriveType::Remote,
            _ => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "drive_type",
                    reason: "unknown drive type",
                });
            }
        };

        // Read NULL symbol.
        Padding::<1>::read(src);

        Ok(Self { letter, drive_type })
    }
}

impl Encode for Drive {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u8(cast_int!(u32::from(self.letter), "drive letter")?);
        dst.write_u8(cast_int!(u32::from(':'), "colon")?);

        let drive_type = match self.drive_type {
            DriveType::Fixed => Self::DRIVE_FIXED,
            DriveType::Removable => Self::DRIVE_REMOVABLE,
            DriveType::CdRom => Self::DRIVE_CDROM,
            DriveType::Remote => Self::DRIVE_REMOTE,
        };

        dst.write_u8(cast_int!(u32::from(drive_type), "drive_type")?);
        dst.write_u8(0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Drives(pub Vec<Drive>);

impl Drives {
    // Can't implement Decode trait since we need to pass length to find out the count of drives.
    /// # Errors
    ///
    /// Returns an error in one of the following cases:
    /// * `length` is not a multiple of [`Drive::FIXED_PART_SIZE`].
    /// * `src` does not contain enough data to read "`length` / [`Drive::FIXED_PART_SIZE`]" [`Drive`]s.
    pub fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        ensure_size!(in: src, size: length);

        if !length.is_multiple_of(Drive::FIXED_PART_SIZE) {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "drives",
                reason: "non-integral amount of drives",
            });
        }

        let drives_count = length / Drive::FIXED_PART_SIZE;

        let mut drives = Vec::with_capacity(drives_count);
        for _ in 0..drives_count {
            drives.push(Drive::decode_cursor(src)?);
        }

        Ok(Self(drives))
    }

    /// # Errors
    ///
    /// Returns an error if `src.len()` is not a multiple of [`Drive::FIXED_PART_SIZE`].
    pub fn decode(src: &[u8]) -> Result<Self, Error> {
        let mut cursor = ReadCursor::new(src);
        Self::decode_cursor(&mut cursor, src.len())
    }
}

impl StaticName for Drives {
    const NAME: &'static str = "Drives";
}

impl Encode for Drives {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        for drive in &self.0 {
            drive.encode_cursor(dst)?;
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = self.0.len().saturating_mul(Drive::FIXED_PART_SIZE);
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum DirectoryParam {
    /// Reception of a file name and attributes.
    FileAttributes,
    /// Reception of a directory name.
    DirectoryName,
    /// Reception of a list of drives.
    DrivesResponse,
    /// Indicates that server has finished a directory traversing.
    DirectoryEnd,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DirectoryPacket<'a> {
    pub data: VncSlice<'a>,
    pub directory_param: DirectoryParam,
}

impl TryFrom<ContentParam> for DirectoryParam {
    type Error = Error;

    fn try_from(value: ContentParam) -> Result<Self, Self::Error> {
        match value {
            ContentParam::FILE_RESPONSE => Ok(DirectoryParam::FileAttributes),
            ContentParam::DIRECTORY_RESPONSE => Ok(DirectoryParam::DirectoryName),
            ContentParam::DRIVES_RESPONSE => Ok(DirectoryParam::DrivesResponse),
            // Any unknown content param is treated as end of a directory traversing on the remote system.
            // See: https://github.com/ultravnc/UltraVNC/blob/b6ac407b06bcfd0e041c32125f2850504efc3dc7/vncviewer/FileTransfer.cpp#L532-L538
            ContentParam(_) => Ok(DirectoryParam::DirectoryEnd),
        }
    }
}

impl From<DirectoryParam> for ContentParam {
    fn from(value: DirectoryParam) -> Self {
        match value {
            DirectoryParam::FileAttributes => ContentParam::FILE_RESPONSE,
            DirectoryParam::DirectoryName => ContentParam::DIRECTORY_RESPONSE,
            DirectoryParam::DrivesResponse => ContentParam::DRIVES_RESPONSE,
            DirectoryParam::DirectoryEnd => ContentParam(0),
        }
    }
}

impl StaticName for DirectoryPacket<'_> {
    const NAME: &'static str = "DirectoryPacket";
}

impl FindLength for DirectoryPacket<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'a, 'de: 'a> Decode<'de> for DirectoryPacket<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader {
            content_param, length, ..
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);

        Ok(Self {
            data: VncSlice::from(src.read_slice(length)),
            directory_param: DirectoryParam::try_from(content_param)?,
        })
    }
}

impl Encode for DirectoryPacket<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "self.frame_length() >= UltraFileTransferSubHeader::FIXED_PART_SIZE, so no underflow can occur"
        )]
        let length = cast_length!(
            self.frame_length() - UltraFileTransferSubHeader::FIXED_PART_SIZE,
            "length"
        )?;

        UltraFileTransferSubHeader {
            content_param: ContentParam::from(self.directory_param),
            size: 0,
            length,
        }
        .encode_cursor(dst)?;

        dst.write_slice(self.data.as_bytes());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let frame_length = UltraFileTransferSubHeader::FIXED_PART_SIZE.saturating_add(self.data.len());
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
    }
}

impl IntoOwned for DirectoryPacket<'_> {
    type Owned = DirectoryPacket<'static>;

    fn into_owned(self) -> Self::Owned {
        DirectoryPacket {
            data: self.data.into_owned(),
            directory_param: self.directory_param,
        }
    }
}

use alloc::vec::Vec;

use ironvnc_core::{
    cast_int, cast_length, ensure_fixed_part_size, ensure_size, Decode, Encode, Error, FindLength, IntoOwned, Padding,
    ReadCursor, StaticName, VncStr, WriteCursor,
};

use super::{ContentParam, UltraFileTransferSubHeader};

/// The fields meanings are the same as for [_WIN32_FIND_DATAA_](WIN32_FIND_DATAA).
///
/// WIN32_FIND_DATAA: https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-win32_find_dataa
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
        8 /* write_time */ + 8 /* size */ + 4 /* dwReserved0 */ + 4 /* dwReserved1 */ + 4 /* dwFileType */
         + 4 /* dwCreatorType */ + 1 /* wFinderFlags */;

    // Can't implement Decode trait since we need to pass length to find out the file name size.
    fn decode_cursor<'de: 'a>(src: &mut ReadCursor<'de>, length: usize) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        if length < FileData::FIXED_PART_SIZE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "data",
                reason: "data length is less than is expected to parse FileData",
            });
        }

        let attributes = src.read_u32();

        // `creation_time`, `access_time` and `write_time` are `FILETIME`s structures.
        // They come as pairs of low and high `u32`s.
        // See https://learn.microsoft.com/ru-ru/windows/win32/api/minwinbase/ns-minwinbase-filetime.
        let creation_time = src.read_u64_low_high();
        let access_time = src.read_u64_low_high();
        let write_time = src.read_u64_low_high();

        let size = src.read_u64_high_low();

        // Skip dwReserved0 amd dwReserved1.
        Padding::<8>::read(src);

        let name_length = length - FileData::FIXED_PART_SIZE;
        ensure_size!(in: src, size: name_length);
        let name = VncStr::from_slice(src.read_slice(name_length));

        // Skip _dwFileType_, _dwCreatorType_ and _wFinderFlags_ since they are always zero.
        Padding::<9>::read(src);

        Ok(FileData {
            attributes,
            creation_time,
            access_time,
            write_time,
            size,
            name,
        })
    }
}

impl Encode for FileData<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(self.attributes);
        dst.write_u64_low_high(self.creation_time);
        dst.write_u64_low_high(self.access_time);
        dst.write_u64_low_high(self.write_time);

        dst.write_u64_high_low(self.size);

        // Write dwReserved0 and dwReserved1.
        Padding::<8>::write(dst);

        dst.write_slice(self.name.as_bytes());

        // Write _dwFileType_, _dwCreatorType_ and _wFinderFlags_. They are always zero.
        Padding::<9>::write(dst);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        FileData::FIXED_PART_SIZE + self.name.len()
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
                })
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
    const FIXED_PART_SIZE: usize = 1 /* NULL */;
}

impl Drives {
    // Can't implement Decode trait since we need to pass length to find out the count of drives.
    fn decode_cursor(src: &mut ReadCursor<'_>, length: usize) -> Result<Self, Error> {
        ensure_size!(in: src, size: length);

        if length != 0 && (length - 1) % Drive::FIXED_PART_SIZE != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "drives",
                reason: "non-integral amount of drives",
            });
        }

        let drives_count = (length - 1) / Drive::FIXED_PART_SIZE;

        let mut drives = Vec::with_capacity(drives_count);
        for _ in 0..drives_count {
            drives.push(Drive::decode_cursor(src)?);
        }

        // Drives list ends with a NULL.
        Padding::<1>::read(src);

        Ok(Self(drives))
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

        // Drives list ends with a NULL.
        dst.write_u8(0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        self.0.len() * Drive::FIXED_PART_SIZE + Self::FIXED_PART_SIZE
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum DirectoryPacket<'a> {
    /// Reception of a file name and attributes.
    FileAttributes(FileData<'a>),
    /// Reception of a directory name.
    DirectoryName(VncStr<'a>),
    /// Reception of a list of drives.
    DrivesResponse(Drives),
    /// Indicates that server has finished a directory traversing.
    DirectoryEnd,
}

impl DirectoryPacket<'_> {
    fn content_param(&self) -> ContentParam {
        match self {
            DirectoryPacket::FileAttributes(_) => ContentParam::FILE_RESPONSE,
            DirectoryPacket::DirectoryName(_) => ContentParam::DIRECTORY_RESPONSE,
            DirectoryPacket::DrivesResponse(_) => ContentParam::DRIVES_RESPONSE,
            DirectoryPacket::DirectoryEnd => ContentParam(0),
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

        let packet = match content_param {
            ContentParam::FILE_RESPONSE => DirectoryPacket::FileAttributes(FileData::decode_cursor(src, length)?),
            ContentParam::DIRECTORY_RESPONSE => {
                DirectoryPacket::DirectoryName(VncStr::from_slice(src.read_slice(length)))
            }
            ContentParam::DRIVES_RESPONSE => DirectoryPacket::DrivesResponse(Drives::decode_cursor(src, length)?),
            // Any unknown content param is treated as end of a directory traversing on the remote system.
            // See: https://github.com/ultravnc/UltraVNC/blob/b6ac407b06bcfd0e041c32125f2850504efc3dc7/vncviewer/FileTransfer.cpp#L532-L538.
            _ => {
                let _ = src.read_slice(length);
                DirectoryPacket::DirectoryEnd
            }
        };

        Ok(packet)
    }
}

impl Encode for DirectoryPacket<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let length = cast_length!(
            self.frame_length() - UltraFileTransferSubHeader::FIXED_PART_SIZE,
            "length"
        )?;

        UltraFileTransferSubHeader {
            content_param: self.content_param(),
            size: 0,
            length,
        }
        .encode_cursor(dst)?;

        match &self {
            DirectoryPacket::FileAttributes(file_data) => {
                file_data.encode_cursor(dst)?;
            }
            DirectoryPacket::DirectoryName(name) => {
                dst.write_slice(name.as_bytes());
            }
            DirectoryPacket::DrivesResponse(drives) => {
                drives.encode_cursor(dst)?;
            }
            DirectoryPacket::DirectoryEnd => {}
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        UltraFileTransferSubHeader::FIXED_PART_SIZE
            + match &self {
                DirectoryPacket::FileAttributes(file_data) => file_data.frame_length(),
                DirectoryPacket::DirectoryName(name) => name.len(),
                DirectoryPacket::DrivesResponse(drives) => drives.frame_length(),
                DirectoryPacket::DirectoryEnd => 0,
            }
    }
}

impl IntoOwned for DirectoryPacket<'_> {
    type Owned = DirectoryPacket<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            DirectoryPacket::FileAttributes(file_data) => DirectoryPacket::FileAttributes(file_data.into_owned()),
            DirectoryPacket::DirectoryName(name) => DirectoryPacket::DirectoryName(name.into_owned()),
            DirectoryPacket::DrivesResponse(drives) => DirectoryPacket::DrivesResponse(drives),
            DirectoryPacket::DirectoryEnd => DirectoryPacket::DirectoryEnd,
        }
    }
}

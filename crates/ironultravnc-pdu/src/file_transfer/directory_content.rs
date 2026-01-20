use ironvnc_core::{
    Decode, Encode, Error, FindLength, IntoOwned, ReadCursor, StaticName, VncStr, WriteCursor, cast_length, ensure_size,
};

use super::{ContentParam, UltraFileTransferSubHeader};

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum LocationRequest<'a> {
    /// Asks for the content of a given server directory.
    DirectoryContent(VncStr<'a>),
    /// Request the server's drives list.
    DrivesList,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct DirectoryContentRequest<'a>(pub LocationRequest<'a>);

impl StaticName for DirectoryContentRequest<'_> {
    const NAME: &'static str = "DirectoryContentRequest";
}

impl FindLength for DirectoryContentRequest<'_> {
    const FIXED_PART_SIZE: usize = UltraFileTransferSubHeader::FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        UltraFileTransferSubHeader::find_frame_length(bytes)
    }
}

impl<'a, 'de: 'a> Decode<'de> for DirectoryContentRequest<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        let UltraFileTransferSubHeader {
            content_param, length, ..
        } = UltraFileTransferSubHeader::decode_cursor(src)?;

        ensure_size!(in: src, size: length);

        let data = src.read_slice(length);

        let location_request = match content_param {
            ContentParam::DIRECTORY_CONTENT_REQUEST => LocationRequest::DirectoryContent(VncStr::from_slice(data)),
            ContentParam::DRIVES_LIST_REQUEST => LocationRequest::DrivesList,
            _ => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "content param",
                    reason: "unknown content param of directory content message",
                });
            }
        };

        Ok(Self(location_request))
    }
}

impl Encode for DirectoryContentRequest<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        let content_param;
        let length;

        let data = match &self.0 {
            LocationRequest::DirectoryContent(path) => {
                length = cast_length!(path.len(), "UltraFileTransfer", "directory path length")?;
                content_param = ContentParam::DIRECTORY_CONTENT_REQUEST;
                path.as_bytes()
            }
            LocationRequest::DrivesList => {
                length = 0;
                content_param = ContentParam::DRIVES_LIST_REQUEST;
                &[]
            }
        };

        UltraFileTransferSubHeader {
            content_param,
            size: 0,
            length,
        }
        .encode_cursor(dst)?;

        dst.write_slice(data);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        let path_length = match &self.0 {
            LocationRequest::DrivesList => 0,
            LocationRequest::DirectoryContent(path) => path.len(),
        };

        let body_length = UltraFileTransferSubHeader::FIXED_PART_SIZE.saturating_add(path_length);
        debug_assert_ne!(body_length, usize::MAX);
        body_length
    }
}

impl IntoOwned for DirectoryContentRequest<'_> {
    type Owned = DirectoryContentRequest<'static>;

    fn into_owned(self) -> Self::Owned {
        match self.0 {
            LocationRequest::DrivesList => DirectoryContentRequest(LocationRequest::DrivesList),
            LocationRequest::DirectoryContent(path) => {
                DirectoryContentRequest(LocationRequest::DirectoryContent(path.into_owned()))
            }
        }
    }
}

use ironvnc_core::{
    cast_int, cast_length, check_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing, BodyFindLength,
    DecodeBody, EncodeBody, Error, GetHint, Hint, IntoOwned, ReadCursor, StaticName, TypeTag, VncStr, WriteCursor,
};

#[derive(Debug, Copy, Clone)]
pub struct UltraFileTransferVersion(u8);

impl UltraFileTransferVersion {
    pub const OLD: Self = Self(1); // Servers with version lower 19.
    pub const V2: Self = Self(2); // Base FR protocol version.
    pub const V3: Self = Self(2); // New FT protocol session messages.
}

#[derive(PartialEq, Eq)]
struct ContentType(u8);

impl ContentType {
    const DIRECTORY_CONTENT_REQUEST: Self = Self(1);

    const ABORT: Self = Self(7);
    const SESSION_START: Self = Self(15);
    const SESSION_END: Self = Self(16);
}

#[derive(PartialEq, Eq)]
struct ContentParam(u16);

impl ContentParam {
    const DIRECTORY_CONTENT_REQUEST: Self = Self(1);
    const DRIVES_LIST_REQUEST: Self = Self(2);
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum LocationRequest<'a> {
    /// Asks for the content of a given server directory.
    DirectoryContent(VncStr<'a>),
    /// Request the server's drives list.
    DrivesList,
}

#[derive(Debug, Copy, Clone)]
pub enum UltraFileTransferHint {
    DirectoryRequest,
    Abort,
    SessionStart,
    SessionEnd,
}

impl Hint for UltraFileTransferHint {
    fn as_str(&self) -> &'static str {
        match &self {
            UltraFileTransferHint::DirectoryRequest => "DirectoryRequest",
            UltraFileTransferHint::Abort => "Abort",
            UltraFileTransferHint::SessionStart => "SessionStart",
            UltraFileTransferHint::SessionEnd => "SessionEnd",
        }
    }
}

/// _Ultra_ file transfer message extracted from [_Ultra_ source code](source).
/// ```not_rust
/// typedef struct _rfbFileTransferMsg {
///     CARD8 type;         /* always rfbFileTransfer */
///     CARD8 contentType;  // See defines below
///     CARD16 contentParam;// Other possible content classification (Dir or File name, etc..)
///     CARD32 size;        // FileSize or packet index or error or other
///     // CARD32 sizeH;        // Additional 32Bits params to handle big values. Only for V2 (we want backward compatibility between all V1 versions)
///     CARD32 length;
///     /* followed by data char text[length] */
/// } rfbFileTransferMsg;
/// ```
///
/// [Source](https://github.com/ultravnc/UltraVNC/blob/b6ac407b06bcfd0e041c32125f2850504efc3dc7/rfb/rfbproto.h#L1109-L1117.)
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum UltraFileTransfer<'a> {
    /// Asks for the content of a given location at the server side.
    DirectoryContentRequest(LocationRequest<'a>),
    /// It's a session abort if there's ongoing file transfer.
    ///
    /// Otherwise, It's sent by an ancient server(<= 18) in response to permission request.
    /// The permission value has the following meaning:
    /// * u32::MAX - File transfer is not allowed.
    /// * Other - File transfer is available.
    ///
    /// See: [UltraVNC source code][source].
    ///
    /// The version is set to  the file transfer version when sent from client and equal to 0 when sent from the server.
    ///
    /// [source]: https://github.com/ultravnc/UltraVNC/blob/29de68dbb015c5c1607125da785c8fd4218dd7ce/vncviewer/FileTransfer.cpp#L602-L620
    Abort { permission: u32, version: u16 },
    /// Indicates a Client has the file transfer gui open.
    SessionStart,
    /// Indicates a Client has closed the file transfer gui.
    SessionEnd,
}

impl TypeTag for UltraFileTransfer<'_> {
    const MESSAGE_TYPE: u8 = 7;
}

impl GetHint for UltraFileTransfer<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            UltraFileTransfer::DirectoryContentRequest(_) => &UltraFileTransferHint::DirectoryRequest,
            UltraFileTransfer::Abort { .. } => &UltraFileTransferHint::Abort,
            UltraFileTransfer::SessionStart => &UltraFileTransferHint::SessionStart,
            UltraFileTransfer::SessionEnd => &UltraFileTransferHint::SessionEnd,
        }
    }
}

impl BodyFindLength for UltraFileTransfer<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* contentType */ + 2 /* contentParam */ + 4 /* size */ + 4 /* length */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::BODY_FIXED_PART_SIZE);

        let mut src = ReadCursor::new(bytes);

        let _content_type = src.read_u8();
        let _content_param = src.read_u16();
        let _size = src.read_u32();

        let length: usize = cast_int!(src.read_u32(), Self::NAME, "length")?;

        Ok(Some(Self::BODY_FIXED_PART_SIZE + length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for UltraFileTransfer<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let content_type = ContentType(src.read_u8());

        let content_param = ContentParam(src.read_u16());
        let size = src.read_u32();
        let length: usize = cast_int!(src.read_u32(), Self::NAME, "length")?;

        ensure_size!(in: src, size: length);
        let data = src.read_slice(length);

        match content_type {
            ContentType::DIRECTORY_CONTENT_REQUEST => match content_param {
                ContentParam::DIRECTORY_CONTENT_REQUEST => Ok(Self::DirectoryContentRequest(
                    LocationRequest::DirectoryContent(VncStr::from_slice(data)),
                )),
                ContentParam::DRIVES_LIST_REQUEST => Ok(Self::DirectoryContentRequest(LocationRequest::DrivesList)),
                _ => Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "content param",
                    reason: "unknown content param of directory content message",
                }),
            },
            ContentType::ABORT => Ok(Self::Abort {
                permission: size,
                version: content_param.0,
            }),
            ContentType::SESSION_START => Ok(Self::SessionStart),
            ContentType::SESSION_END => Ok(Self::SessionEnd),
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "content type",
                reason: "unknown content type",
            }),
        }
    }
}

impl EncodeBody for UltraFileTransfer<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        let content_type;
        let content_param;
        let size;
        let length;

        match &self {
            UltraFileTransfer::DirectoryContentRequest(location_request) => {
                content_type = ContentType::DIRECTORY_CONTENT_REQUEST;
                size = 0;
                match location_request {
                    LocationRequest::DirectoryContent(path) => {
                        content_param = ContentParam::DIRECTORY_CONTENT_REQUEST;
                        length = cast_length!(path.len(), "directory path length")?;
                    }
                    LocationRequest::DrivesList => {
                        length = 0;
                        content_param = ContentParam::DRIVES_LIST_REQUEST;
                    }
                }
            }
            UltraFileTransfer::Abort { permission, version } => {
                content_type = ContentType::ABORT;
                content_param = ContentParam(*version);
                size = *permission;
                length = 0;
            }
            UltraFileTransfer::SessionStart => {
                content_type = ContentType::SESSION_START;
                content_param = ContentParam(0);
                size = 0;
                length = 0;
            }
            UltraFileTransfer::SessionEnd => {
                content_type = ContentType::SESSION_END;
                content_param = ContentParam(0);
                size = 0;
                length = 0;
            }
        }

        dst.write_u8(content_type.0);
        dst.write_u16(content_param.0);
        dst.write_u32(size);
        dst.write_u32(length);

        if let UltraFileTransfer::DirectoryContentRequest(LocationRequest::DirectoryContent(path)) = &self {
            dst.write_slice(path.as_bytes());
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
            + match self {
                UltraFileTransfer::DirectoryContentRequest(LocationRequest::DirectoryContent(path)) => path.len(),
                UltraFileTransfer::DirectoryContentRequest(LocationRequest::DrivesList) => 0,
                UltraFileTransfer::Abort { .. } => 0,
                UltraFileTransfer::SessionStart => 0,
                UltraFileTransfer::SessionEnd => 0,
            }
    }
}

impl IntoOwned for UltraFileTransfer<'_> {
    type Owned = UltraFileTransfer<'static>;

    fn into_owned(self) -> Self::Owned {
        match self {
            UltraFileTransfer::SessionStart => UltraFileTransfer::SessionStart,
            UltraFileTransfer::SessionEnd => UltraFileTransfer::SessionEnd,
            UltraFileTransfer::Abort { version, permission } => UltraFileTransfer::Abort { version, permission },
            UltraFileTransfer::DirectoryContentRequest(LocationRequest::DrivesList) => {
                UltraFileTransfer::DirectoryContentRequest(LocationRequest::DrivesList)
            }
            UltraFileTransfer::DirectoryContentRequest(LocationRequest::DirectoryContent(path)) => {
                UltraFileTransfer::DirectoryContentRequest(LocationRequest::DirectoryContent(path.into_owned()))
            }
        }
    }
}

impl_pdu_borrowing!(UltraFileTransfer, OwnedUltraFileTransfer);

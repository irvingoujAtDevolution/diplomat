pub use abort::Abort;
pub use directory_content::{DirectoryContentRequest, LocationRequest};
pub use directory_packet::{DirectoryPacket, DirectoryParam, Drive, DriveType, Drives, FileData};
pub use file_checksums::{FileChecksums, OwnedFileChecksums};
pub use file_header::{FileHeader, FileStatus, OwnedFileHeader, SystemTime};
pub use file_packet::{FilePacket, OwnedFilePacket};
pub use file_transfer_request::FileTransferRequest;
use ironvnc_core::{
    BodyFindLength, Decode as _, DecodeBody, Encode as _, EncodeBody, Error, ErrorContext, FindLength as _, GetHint,
    Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, TypeTag, WriteCursor, check_body_fixed_part_size,
    ensure_body_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod,
};

pub use crate::file_transfer::command::{
    CommandRequest, CommandResponse, CommandResponseStatus, CommandType, OwnedCommandRequest, OwnedCommandResponse,
    RENAME_COMMAND_PATHS_SEPARATOR,
};
pub use crate::file_transfer::file_accept_header::{FileAcceptHeader, FileAcceptHeaderStatus, OwnedFileAcceptHeader};
pub use crate::file_transfer::file_transfer_access::FileTransferAccess;
use crate::file_transfer::sub_header::UltraFileTransferSubHeader;

mod abort;
mod command;
mod directory_content;
mod directory_packet;
mod file_accept_header;
mod file_checksums;
mod file_header;
mod file_packet;
mod file_transfer_access;
mod file_transfer_request;
mod sub_header;

#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UltraFileTransferVersion(pub u8);

impl UltraFileTransferVersion {
    pub const OLD: Self = Self(1); // Servers with version lower 19.
    pub const V2: Self = Self(2); // Base FR protocol version.
    pub const V3: Self = Self(3); // New FT protocol session messages.
}

#[derive(PartialEq, Eq)]
pub(super) struct ContentType(pub u8);

impl ContentType {
    pub(crate) const DIRECTORY_CONTENT_REQUEST: Self = Self(1);
    pub(crate) const DIRECTORY_PACKET: Self = Self(2);
    pub(crate) const FILE_TRANSFER_REQUEST: Self = Self(3);
    pub(crate) const FILE_HEADER: Self = Self(4);
    pub(crate) const FILE_PACKET: Self = Self(5);
    pub(crate) const EOF: Self = Self(6);
    pub(crate) const ABORT: Self = Self(7);
    pub(crate) const FILE_TRANSFER_OFFER: Self = Self(8);
    pub(crate) const FILE_ACCEPT_HEADER: Self = Self(9);
    pub(crate) const COMMAND_REQUEST: Self = Self(10);
    pub(crate) const COMMAND_RESPONSE: Self = Self(11);
    pub(crate) const FILE_CHECKSUMS: Self = Self(12);
    pub(crate) const FILE_TRANSFER_ACCESS: Self = Self(14);
    pub(crate) const SESSION_START: Self = Self(15);
    pub(crate) const SESSION_END: Self = Self(16);
}

#[derive(PartialEq, Eq)]
pub(super) struct ContentParam(pub u16);

impl ContentParam {
    // Client -> Server
    pub(crate) const DIRECTORY_CONTENT_REQUEST: Self = Self(1);
    pub(crate) const DRIVES_LIST_REQUEST: Self = Self(2);
    pub(crate) const DIRECTORY_CREATE_REQUEST: Self = Self(1);
    pub(crate) const FILE_DELETE_REQUEST: Self = Self(4);
    pub(crate) const FILE_RENAME_REQUEST: Self = Self(5);
    pub(crate) const DIRECTORY_RENAME_REQUEST: Self = Self(6);

    // Client <- Server
    pub(crate) const DIRECTORY_RESPONSE: Self = Self(1);
    pub(crate) const FILE_RESPONSE: Self = Self(2);
    pub(crate) const DRIVES_RESPONSE: Self = Self(3);
    pub(crate) const DIRECTORY_CREATE_RESPONSE: Self = Self(4);
    pub(crate) const FILE_DELETE_RESPONSE: Self = Self(7);
    pub(crate) const FILE_RENAME_RESPONSE: Self = Self(8);
    pub(crate) const DIRECTORY_RENAME_RESPONSE: Self = Self(9);
}

#[derive(Debug, Copy, Clone)]
pub enum UltraFileTransferHint {
    DirectoryRequest,
    DirectoryPacket,
    FileTransferRequest,
    FileHeader,
    FilePacket,
    Eof,
    Abort,
    FileTransferOffer,
    FileAcceptHeader,
    CommandRequest,
    CommandResponse,
    FileChecksums,
    FileTransferAccess,
    SessionStart,
    SessionEnd,
}

impl Hint for UltraFileTransferHint {
    fn as_str(&self) -> &'static str {
        match &self {
            UltraFileTransferHint::DirectoryRequest => "DirectoryRequest",
            UltraFileTransferHint::DirectoryPacket => "DirectoryPacket",
            UltraFileTransferHint::FileTransferRequest => "FileTransferRequest",
            UltraFileTransferHint::FileHeader => "FileHeader",
            UltraFileTransferHint::FilePacket => "FilePacket",
            UltraFileTransferHint::Eof => "Eof",
            UltraFileTransferHint::Abort => "Abort",
            UltraFileTransferHint::FileTransferOffer => "FileTransferOffer",
            UltraFileTransferHint::FileAcceptHeader => "FileAcceptHeader",
            UltraFileTransferHint::CommandRequest => "CommandRequest",
            UltraFileTransferHint::CommandResponse => "CommandResponse",
            UltraFileTransferHint::FileChecksums => "FileChecksums",
            UltraFileTransferHint::FileTransferAccess => "FileTransferAccess",
            UltraFileTransferHint::SessionStart => "SessionStart",
            UltraFileTransferHint::SessionEnd => "SessionEnd",
        }
    }
}

/// _Ultra_ file transfer message extracted from [_Ultra_ source code][Source].
/// ```с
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
///  *Receive remote file*:
///  1. Client --> File transfer request                    --> Server
///  2. Client <-- File Header                              <-- Server
///  3. Client --> Checksum (optional)                      --> Server
///  4. Client --> FileHeader with Opened / Failed status   --> Server
///  5. Client <-- File chunks                              <-- Server
///  6. Client <-- EOF                                      <-- Server
///
///  *Send local file*:
///  1. Client --> File transfer offer                      --> Server
///  2. Client <-- File accept header                       <-- Server
///  3. Client <-- Checksum (optional)                      <-- Server
///  4. Client --> File chunks                              --> Server
///  5. Client --> EOF                                      --> Server
///
/// [Source]: https://github.com/ultravnc/UltraVNC/blob/b6ac407b06bcfd0e041c32125f2850504efc3dc7/rfb/rfbproto.h#L1109-L1117
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum UltraFileTransfer<'a> {
    /// Asks for the content of the given location on the server side.
    DirectoryContentRequest(DirectoryContentRequest<'a>),
    /// Server responded with a file name, or directory name or list of drives depends on `tp` value.
    DirectoryPacket(DirectoryPacket<'a>),
    /// Asks the server for the transfer of a given file.
    FileTransferRequest(FileTransferRequest<'a>),
    /// First packet of a file transfer, containing file features.
    FileHeader(FileHeader<'a>),
    /// One chunk of the file.
    FilePacket(FilePacket<'a>),
    /// End of the file transfer (the file has been received or an error happened).
    Eof,
    /// The file transfer must be aborted, whatever the state.
    Abort(Abort),
    /// The client offers to send a file to the server.
    ///
    /// Note:
    /// _UltraVNC_ doesn't handle [FileHeader::status] with [FileStatus::Fail].
    /// Do not try to send it to the server.
    ///
    /// [FileHeader::status]: file_header/struct.FileHeader.html
    /// [FileStatus::Fail]: file_header/enum.FileStatus.html
    FileTransferOffer(FileHeader<'a>),
    /// Server accepts or rejects the file.
    FileAcceptHeader(FileAcceptHeader<'a>),
    /// The client sends a simple command (File Delete, Dir create, etc...).
    CommandRequest(CommandRequest<'a>),
    /// the client receives the server's answer about a simple command.
    CommandResponse(CommandResponse<'a>),
    /// The checksums of the destination file (Delta Transfer).
    FileChecksums(FileChecksums<'a>),
    /// Servers response to file transfer request.
    FileTransferAccess(FileTransferAccess),
    /// Indicates a Client has the file transfer gui open.
    SessionStart,
    /// Indicates a Client has closed the file transfer gui.
    SessionEnd,
}

impl UltraFileTransfer<'_> {
    fn content_type(&self) -> ContentType {
        match &self {
            UltraFileTransfer::DirectoryContentRequest(_) => ContentType::DIRECTORY_CONTENT_REQUEST,
            UltraFileTransfer::DirectoryPacket(_) => ContentType::DIRECTORY_PACKET,
            UltraFileTransfer::FileTransferRequest(_) => ContentType::FILE_TRANSFER_REQUEST,
            UltraFileTransfer::FileHeader(_) => ContentType::FILE_HEADER,
            UltraFileTransfer::FilePacket(_) => ContentType::FILE_PACKET,
            UltraFileTransfer::Eof => ContentType::EOF,
            UltraFileTransfer::Abort(_) => ContentType::ABORT,
            UltraFileTransfer::FileTransferOffer(_) => ContentType::FILE_TRANSFER_OFFER,
            UltraFileTransfer::FileAcceptHeader(_) => ContentType::FILE_ACCEPT_HEADER,
            UltraFileTransfer::CommandRequest(_) => ContentType::COMMAND_REQUEST,
            UltraFileTransfer::CommandResponse(_) => ContentType::COMMAND_RESPONSE,
            UltraFileTransfer::FileChecksums(_) => ContentType::FILE_CHECKSUMS,
            UltraFileTransfer::FileTransferAccess(_) => ContentType::FILE_TRANSFER_ACCESS,
            UltraFileTransfer::SessionStart => ContentType::SESSION_START,
            UltraFileTransfer::SessionEnd => ContentType::SESSION_END,
        }
    }
}

impl TypeTag for UltraFileTransfer<'_> {
    const MESSAGE_TYPE: u8 = 7;
}

impl GetHint for UltraFileTransfer<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            UltraFileTransfer::DirectoryContentRequest(_) => &UltraFileTransferHint::DirectoryRequest,
            UltraFileTransfer::DirectoryPacket(_) => &UltraFileTransferHint::DirectoryPacket,
            UltraFileTransfer::FileTransferRequest(_) => &UltraFileTransferHint::FileTransferRequest,
            UltraFileTransfer::FileHeader(_) => &UltraFileTransferHint::FileHeader,
            UltraFileTransfer::FilePacket(_) => &UltraFileTransferHint::FilePacket,
            UltraFileTransfer::Eof => &UltraFileTransferHint::Eof,
            UltraFileTransfer::Abort(_) => &UltraFileTransferHint::Abort,
            UltraFileTransfer::FileTransferOffer { .. } => &UltraFileTransferHint::FileTransferOffer,
            UltraFileTransfer::FileAcceptHeader(_) => &UltraFileTransferHint::FileAcceptHeader,
            UltraFileTransfer::CommandRequest(_) => &UltraFileTransferHint::CommandRequest,
            UltraFileTransfer::CommandResponse(_) => &UltraFileTransferHint::CommandResponse,
            UltraFileTransfer::FileChecksums(_) => &UltraFileTransferHint::FileChecksums,
            UltraFileTransfer::FileTransferAccess(_) => &UltraFileTransferHint::FileTransferAccess,
            UltraFileTransfer::SessionStart => &UltraFileTransferHint::SessionStart,
            UltraFileTransfer::SessionEnd => &UltraFileTransferHint::SessionEnd,
        }
    }
}

impl BodyFindLength for UltraFileTransfer<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* content type */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let content_type = ContentType(bytes[0]);
        let find_frame_length_fn = match content_type {
            ContentType::DIRECTORY_CONTENT_REQUEST => DirectoryContentRequest::find_frame_length,
            ContentType::DIRECTORY_PACKET => DirectoryPacket::find_frame_length,
            ContentType::FILE_TRANSFER_REQUEST => FileTransferRequest::find_frame_length,
            ContentType::FILE_HEADER => FileHeader::find_frame_length,
            ContentType::FILE_PACKET => FilePacket::find_frame_length,
            ContentType::ABORT => Abort::find_frame_length,
            ContentType::FILE_TRANSFER_OFFER => FileHeader::find_frame_length,
            ContentType::FILE_ACCEPT_HEADER => FileAcceptHeader::find_frame_length,
            ContentType::COMMAND_REQUEST => CommandRequest::find_frame_length,
            ContentType::COMMAND_RESPONSE => CommandResponse::find_frame_length,
            ContentType::FILE_CHECKSUMS => FileChecksums::find_frame_length,
            ContentType::FILE_TRANSFER_ACCESS => FileTransferAccess::find_frame_length,
            ContentType::EOF | ContentType::SESSION_START | ContentType::SESSION_END => {
                UltraFileTransferSubHeader::find_frame_length
            }
            _ => {
                return Err(Error::UnexpectedMessageType {
                    name: "content_type",
                    got: content_type.0,
                });
            }
        };

        let Some(sub_packet_length) = find_frame_length_fn(&bytes[1..])? else {
            return Ok(None);
        };

        Ok(Some(Self::BODY_FIXED_PART_SIZE + sub_packet_length))
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for UltraFileTransfer<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let content_type = ContentType(src.read_u8());

        match content_type {
            ContentType::DIRECTORY_CONTENT_REQUEST => Ok(Self::DirectoryContentRequest(
                DirectoryContentRequest::decode_cursor(src)?,
            )),
            ContentType::DIRECTORY_PACKET => Ok(Self::DirectoryPacket(DirectoryPacket::decode_cursor(src)?)),
            ContentType::FILE_TRANSFER_REQUEST => {
                Ok(Self::FileTransferRequest(FileTransferRequest::decode_cursor(src)?))
            }
            ContentType::FILE_HEADER => Ok(Self::FileHeader(FileHeader::decode_cursor(src)?)),
            ContentType::FILE_PACKET => Ok(Self::FilePacket(FilePacket::decode_cursor(src)?)),
            ContentType::ABORT => Ok(Self::Abort(Abort::decode_cursor(src)?)),
            ContentType::FILE_TRANSFER_OFFER => Ok(Self::FileTransferOffer(FileHeader::decode_cursor(src)?)),
            ContentType::FILE_ACCEPT_HEADER => Ok(Self::FileAcceptHeader(FileAcceptHeader::decode_cursor(src)?)),
            ContentType::COMMAND_REQUEST => Ok(Self::CommandRequest(CommandRequest::decode_cursor(src)?)),
            ContentType::COMMAND_RESPONSE => Ok(Self::CommandResponse(CommandResponse::decode_cursor(src)?)),
            ContentType::FILE_CHECKSUMS => Ok(Self::FileChecksums(FileChecksums::decode_cursor(src)?)),
            ContentType::FILE_TRANSFER_ACCESS => Ok(Self::FileTransferAccess(FileTransferAccess::decode_cursor(src)?)),
            ContentType::SESSION_START | ContentType::SESSION_END | ContentType::EOF => {
                let UltraFileTransferSubHeader { length, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

                ensure_size!(in: src, size: length);
                let _data = src.read_slice(length);

                match content_type {
                    ContentType::SESSION_START => Ok(Self::SessionStart),
                    ContentType::SESSION_END => Ok(Self::SessionEnd),
                    ContentType::EOF => Ok(Self::Eof),
                    _ => unreachable!(),
                }
            }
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

        let content_type = self.content_type();
        dst.write_u8(content_type.0);

        match &self {
            UltraFileTransfer::DirectoryContentRequest(content_request) => {
                content_request.encode_cursor(dst)?;
            }
            UltraFileTransfer::DirectoryPacket(packet) => {
                packet.encode_cursor(dst)?;
            }
            UltraFileTransfer::FileTransferRequest(file_transfer) => {
                file_transfer.encode_cursor(dst)?;
            }
            UltraFileTransfer::FileHeader(file_header) => {
                file_header.encode_cursor(dst)?;
            }
            UltraFileTransfer::FilePacket(file_packet) => file_packet.encode_cursor(dst)?,
            UltraFileTransfer::Abort(abort) => abort.encode_cursor(dst)?,
            UltraFileTransfer::FileTransferOffer(file_header) => file_header.encode_cursor(dst)?,
            UltraFileTransfer::FileAcceptHeader(file_accept) => file_accept.encode_cursor(dst)?,
            UltraFileTransfer::CommandRequest(command_request) => command_request.encode_cursor(dst)?,
            UltraFileTransfer::CommandResponse(command_request) => command_request.encode_cursor(dst)?,
            UltraFileTransfer::FileChecksums(file_checksums) => {
                file_checksums.encode_cursor(dst)?;
            }
            UltraFileTransfer::FileTransferAccess(file_transfer_access) => {
                file_transfer_access.encode_cursor(dst)?;
            }
            UltraFileTransfer::SessionStart | UltraFileTransfer::SessionEnd | UltraFileTransfer::Eof => {
                UltraFileTransferSubHeader {
                    content_param: ContentParam(0),
                    size: 0,
                    length: 0,
                }
                .encode_cursor(dst)?;
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        match self {
            UltraFileTransfer::DirectoryContentRequest(content_request) => {
                Self::BODY_FIXED_PART_SIZE + content_request.frame_length()
            }
            UltraFileTransfer::DirectoryPacket(packet) => Self::BODY_FIXED_PART_SIZE + packet.frame_length(),
            UltraFileTransfer::FileTransferRequest(file_transfer) => {
                Self::BODY_FIXED_PART_SIZE + file_transfer.frame_length()
            }
            UltraFileTransfer::FileHeader(file_header) => Self::BODY_FIXED_PART_SIZE + file_header.frame_length(),
            UltraFileTransfer::FilePacket(file_packet) => Self::BODY_FIXED_PART_SIZE + file_packet.frame_length(),
            UltraFileTransfer::Eof => Self::BODY_FIXED_PART_SIZE + UltraFileTransferSubHeader::FIXED_PART_SIZE,
            UltraFileTransfer::Abort(abort) => Self::BODY_FIXED_PART_SIZE + abort.frame_length(),
            UltraFileTransfer::FileTransferOffer(file_header) => {
                Self::BODY_FIXED_PART_SIZE + file_header.frame_length()
            }
            UltraFileTransfer::FileAcceptHeader(file_accept) => Self::BODY_FIXED_PART_SIZE + file_accept.frame_length(),
            UltraFileTransfer::CommandRequest(command_request) => {
                Self::BODY_FIXED_PART_SIZE + command_request.frame_length()
            }
            UltraFileTransfer::CommandResponse(command_response) => {
                Self::BODY_FIXED_PART_SIZE + command_response.frame_length()
            }
            UltraFileTransfer::FileChecksums(file_checksums) => {
                Self::BODY_FIXED_PART_SIZE + file_checksums.frame_length()
            }
            UltraFileTransfer::FileTransferAccess(file_transfer_access) => {
                Self::BODY_FIXED_PART_SIZE + file_transfer_access.frame_length()
            }
            UltraFileTransfer::SessionStart => Self::BODY_FIXED_PART_SIZE + UltraFileTransferSubHeader::FIXED_PART_SIZE,
            UltraFileTransfer::SessionEnd => Self::BODY_FIXED_PART_SIZE + UltraFileTransferSubHeader::FIXED_PART_SIZE,
        }
    }
}

impl IntoOwned for UltraFileTransfer<'_> {
    type Owned = OwnedUltraFileTransfer;

    fn into_owned(self) -> Self::Owned {
        match self {
            UltraFileTransfer::DirectoryContentRequest(content_requests) => {
                UltraFileTransfer::DirectoryContentRequest(content_requests.into_owned())
            }
            UltraFileTransfer::DirectoryPacket(packet) => UltraFileTransfer::DirectoryPacket(packet.into_owned()),
            UltraFileTransfer::FileTransferRequest(file_transfer) => {
                UltraFileTransfer::FileTransferRequest(file_transfer.into_owned())
            }
            UltraFileTransfer::FileHeader(file_header) => UltraFileTransfer::FileHeader(file_header.into_owned()),
            UltraFileTransfer::FilePacket(file_packet) => UltraFileTransfer::FilePacket(file_packet.into_owned()),
            UltraFileTransfer::Eof => UltraFileTransfer::Eof,
            UltraFileTransfer::Abort(abort) => UltraFileTransfer::Abort(abort),
            UltraFileTransfer::FileTransferOffer(file_header) => {
                UltraFileTransfer::FileTransferOffer(file_header.into_owned())
            }
            UltraFileTransfer::FileAcceptHeader(file_accept) => {
                UltraFileTransfer::FileAcceptHeader(file_accept.into_owned())
            }
            UltraFileTransfer::CommandRequest(command_request) => {
                UltraFileTransfer::CommandRequest(command_request.into_owned())
            }
            UltraFileTransfer::CommandResponse(command_response) => {
                UltraFileTransfer::CommandResponse(command_response.into_owned())
            }
            UltraFileTransfer::FileChecksums(file_checksums) => {
                UltraFileTransfer::FileChecksums(file_checksums.into_owned())
            }
            UltraFileTransfer::FileTransferAccess(file_transfer_access) => {
                UltraFileTransfer::FileTransferAccess(file_transfer_access)
            }
            UltraFileTransfer::SessionStart => UltraFileTransfer::SessionStart,
            UltraFileTransfer::SessionEnd => UltraFileTransfer::SessionEnd,
        }
    }
}

impl_pdu_borrowing!(UltraFileTransfer, OwnedUltraFileTransfer);

/// Client have to send this message as a response to server's [FileHeader] message
/// with the information whether it accepts the file.
///
/// This message should never be handled on the client side because it is never sent by the server
/// and can be mistaken for [`UltraFileTransfer`].
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct UltraFileTransferHeaderResponse {
    file_size: u32,
}

impl StaticHint for UltraFileTransferHeaderResponse {
    const HINT: &'static dyn Hint = &UltraFileTransferHeaderResponseHint;
}

impl TypeTag for UltraFileTransferHeaderResponse {
    const MESSAGE_TYPE: u8 = UltraFileTransfer::MESSAGE_TYPE;
}

impl BodyFindLength for UltraFileTransferHeaderResponse {
    const BODY_FIXED_PART_SIZE: usize = 1 /* content type */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        Ok(Some(
            Self::BODY_FIXED_PART_SIZE + UltraFileTransferSubHeader::FIXED_PART_SIZE,
        ))
    }
}

impl<'de> DecodeBody<'de> for UltraFileTransferHeaderResponse {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let content_type = src.read_u8();

        if content_type != ContentType::FILE_HEADER.0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "content type",
                reason: "unknown content type",
            });
        };

        ensure_size!(in: src, size: UltraFileTransferSubHeader::FIXED_PART_SIZE);

        let UltraFileTransferSubHeader { size, .. } = UltraFileTransferSubHeader::decode_cursor(src)?;

        Ok(Self { file_size: size })
    }
}

impl EncodeBody for UltraFileTransferHeaderResponse {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        dst.write_u8(ContentType::FILE_HEADER.0);

        UltraFileTransferSubHeader {
            content_param: ContentParam(0),
            size: self.file_size,
            length: 0,
        }
        .encode_cursor(dst)?;

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + UltraFileTransferSubHeader::FIXED_PART_SIZE
    }
}

#[derive(Debug)]
pub struct UltraFileTransferHeaderResponseHint;

impl Hint for UltraFileTransferHeaderResponseHint {
    fn as_str(&self) -> &'static str {
        "UltraFileTransferHeaderResponse"
    }
}

impl UltraFileTransferHeaderResponse {
    /// Client accepts the file advertised by the server in [FileHeader] message .
    pub fn accept(file_size: u32) -> Result<Self, Error> {
        if file_size == u32::MAX {
            return Err(Error::Other {
                context: ErrorContext::new("file size can't be equal to u32::MAX since it's reserved value"),
            });
        }

        Ok(UltraFileTransferHeaderResponse { file_size })
    }

    /// Client rejects the file advertised by the server in [FileHeader] message.
    pub fn reject() -> Self {
        UltraFileTransferHeaderResponse {
            // 32::MAX means that client has failed to open the file.
            file_size: u32::MAX,
        }
    }
}

impl_pdu_pod!(UltraFileTransferHeaderResponse);

use alloc::vec::Vec;
use core::fmt::Debug;

use ironvnc_core::{
    cast_length, check_size, decode_string, encode_string, ensure_size, impl_pdu_borrowing, Decode, Encode, Error,
    FindLength, Hint, IntoOwned, Padding, PixelFormat, ReadCursor, StaticHint, VncStr, WriteCursor,
};

const TGHT_VENDOR: &[u8; 4] = b"TGHT";
const GGI_VENDOR: &[u8; 4] = b"GGI_";
const STDV_VENDOR: &[u8; 4] = b"STDV";
const TRDV_VENDOR: &[u8; 4] = b"TRDV";
const TRBO_VENDOR: &[u8; 4] = b"TRBO";

const FILE_LIST_DATA_SIGNATURE: &[u8; 8] = b"FTS_LSDT";
const FILE_DOWNLOAD_DATA_SIGNATURE: &[u8; 8] = b"FTS_DNDT";
const FILE_UPLOAD_CANCEL_SIGNATURE: &[u8; 8] = b"FTS_UPCN";
const FILE_DOWNLOAD_FAILED_SIGNATURE: &[u8; 8] = b"FTS_DNFL";
const END_OF_CONTINUOUS_UPDATES_SIGNATURE: &[u8; 8] = b"CUS_EOCU";
const GII_SERVER_MESSAGE_SIGNATURE: &[u8; 8] = b"GII_SERV";

const FILE_LIST_REQUEST_SIGNATURE: &[u8; 8] = b"FTC_LSRQ";
const FILE_DOWNLOAD_REQUEST_SIGNATURE: &[u8; 8] = b"FTC_DNRQ";
const FILE_UPLOAD_REQUEST_SIGNATURE: &[u8; 8] = b"FTC_UPRQ";
const FILE_UPLOAD_DATA_SIGNATURE: &[u8; 8] = b"FTC_UPDT";
const FILE_DOWNLOAD_CANCEL_SIGNATURE: &[u8; 8] = b"FTC_DNCN";
const FILE_UPLOAD_FAILED_SIGNATURE: &[u8; 8] = b"FTC_UPFL";
const FILE_CREATE_DIRECTORY_REQUEST_SIGNATURE: &[u8; 8] = b"FTC_FCDR";
const ENABLE_CONTINUOUS_UPDATES_SIGNATURE: &[u8; 8] = b"CUC_ENCU";
const VIDEO_RECTANGLE_SELECTION_SIGNATURE: &[u8; 8] = b"VRECTSEL";
const GII_CLIENT_MESSAGE_SIGNATURE: &[u8; 8] = b"GII_CLNT";

const RAW_ENCODING_SIGNATURE: &[u8; 8] = b"RAW_____";
const COPYRECT_ENCODING_SIGNATURE: &[u8; 8] = b"COPYRECT";
const RRE_ENCODING_SIGNATURE: &[u8; 8] = b"RRE_____";
const CORRE_ENCODING_SIGNATURE: &[u8; 8] = b"CORRE___";
const HEXTILE_ENCODING_SIGNATURE: &[u8; 8] = b"HEXTILE_";
const ZLIB_ENCODING_SIGNATURE: &[u8; 8] = b"ZLIB____";
const TIGHT_ENCODING_SIGNATURE: &[u8; 8] = b"TIGHT___";
const ZLIBHEX_ENCODING_SIGNATURE: &[u8; 8] = b"ZLIBHEX_";
const JPEG_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"JPEGQLVL";
const DESKTOP_SIZE_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"NEWFBSIZ";
const LASTRECT_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"LASTRECT";
const POINTER_POSITION_SIGNATURE: &[u8; 8] = b"POINTPOS";
const CURSOR_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"RCHCURSR";
const X_CURSOR_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"X11CURSR";
const COMPRESSION_LEVEL_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"COMPRLVL";
const GII_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"GII_____";
const JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"FINEQLVL";
const JPEG_SUBSAMPLING_LEVEL_PSEUDO_ENCODING_SIGNATURE: &[u8; 8] = b"SSAMPLVL";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TightServerInitPduHint;

impl Hint for TightServerInitPduHint {
    fn as_str(&self) -> &'static str {
        "TightServerInit"
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum TightServerMessage {
    FileListData,
    FileDownloadData,
    FileUploadCancel,
    FileDownloadFailed,
    EndOfContinuousUpdates,
    GiiServerMessage,
}

impl TightServerMessage {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    fn try_from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Result<Self, Error> {
        match (code, vendor, signature) {
            (130, TGHT_VENDOR, FILE_LIST_DATA_SIGNATURE) => Ok(Self::FileListData),
            (131, TGHT_VENDOR, FILE_DOWNLOAD_DATA_SIGNATURE) => Ok(Self::FileDownloadData),
            (132, TGHT_VENDOR, FILE_UPLOAD_CANCEL_SIGNATURE) => Ok(Self::FileUploadCancel),
            (133, TGHT_VENDOR, FILE_DOWNLOAD_FAILED_SIGNATURE) => Ok(Self::FileDownloadFailed),
            (150, TGHT_VENDOR, END_OF_CONTINUOUS_UPDATES_SIGNATURE) => Ok(Self::EndOfContinuousUpdates),
            (253, GGI_VENDOR, GII_SERVER_MESSAGE_SIGNATURE) => Ok(Self::GiiServerMessage),
            _ => Err(Error::InvalidMessage {
                name: "ServerMessage",
                field: "message",
                reason: "unknown server message value",
            }),
        }
    }

    fn code(&self) -> i32 {
        match self {
            TightServerMessage::FileListData => 130,
            TightServerMessage::FileDownloadData => 131,
            TightServerMessage::FileUploadCancel => 132,
            TightServerMessage::FileDownloadFailed => 133,
            TightServerMessage::EndOfContinuousUpdates => 150,
            TightServerMessage::GiiServerMessage => 253,
        }
    }

    fn vendor(&self) -> &[u8; 4] {
        match self {
            TightServerMessage::FileListData
            | TightServerMessage::FileDownloadData
            | TightServerMessage::FileUploadCancel
            | TightServerMessage::FileDownloadFailed
            | TightServerMessage::EndOfContinuousUpdates => TGHT_VENDOR,
            TightServerMessage::GiiServerMessage => GGI_VENDOR,
        }
    }

    fn signature(&self) -> &[u8; 8] {
        match self {
            TightServerMessage::FileListData => FILE_LIST_DATA_SIGNATURE,
            TightServerMessage::FileDownloadData => FILE_DOWNLOAD_DATA_SIGNATURE,
            TightServerMessage::FileUploadCancel => FILE_UPLOAD_CANCEL_SIGNATURE,
            TightServerMessage::FileDownloadFailed => FILE_DOWNLOAD_FAILED_SIGNATURE,
            TightServerMessage::EndOfContinuousUpdates => END_OF_CONTINUOUS_UPDATES_SIGNATURE,
            TightServerMessage::GiiServerMessage => GII_SERVER_MESSAGE_SIGNATURE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum TightClientMessage {
    FileListRequest,
    FileDownloadRequest,
    FileUploadRequest,
    FileUploadData,
    FileDownloadCancel,
    FileUploadFailed,
    FileCreateDirectoryRequest,
    EnableContinuousUpdates,
    VideoRectangleSelection,
    GiiClientMessage,
}

impl TightClientMessage {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    fn try_from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Result<Self, Error> {
        match (code, vendor, signature) {
            (130, TGHT_VENDOR, FILE_LIST_REQUEST_SIGNATURE) => Ok(Self::FileListRequest),
            (131, TGHT_VENDOR, FILE_DOWNLOAD_REQUEST_SIGNATURE) => Ok(Self::FileDownloadRequest),
            (132, TGHT_VENDOR, FILE_UPLOAD_REQUEST_SIGNATURE) => Ok(Self::FileUploadRequest),
            (133, TGHT_VENDOR, FILE_UPLOAD_DATA_SIGNATURE) => Ok(Self::FileUploadData),
            (134, TGHT_VENDOR, FILE_DOWNLOAD_CANCEL_SIGNATURE) => Ok(Self::FileDownloadCancel),
            (135, TGHT_VENDOR, FILE_UPLOAD_FAILED_SIGNATURE) => Ok(Self::FileUploadFailed),
            (136, TGHT_VENDOR, FILE_CREATE_DIRECTORY_REQUEST_SIGNATURE) => Ok(Self::FileCreateDirectoryRequest),
            (150, TGHT_VENDOR, ENABLE_CONTINUOUS_UPDATES_SIGNATURE) => Ok(Self::EnableContinuousUpdates),
            (151, TGHT_VENDOR, VIDEO_RECTANGLE_SELECTION_SIGNATURE) => Ok(Self::VideoRectangleSelection),
            (253, GGI_VENDOR, GII_CLIENT_MESSAGE_SIGNATURE) => Ok(Self::GiiClientMessage),
            _ => Err(Error::InvalidMessage {
                name: "ClientMessage",
                field: "message",
                reason: "unknown client message value",
            }),
        }
    }

    fn code(&self) -> i32 {
        match self {
            TightClientMessage::FileListRequest => 130,
            TightClientMessage::FileDownloadRequest => 131,
            TightClientMessage::FileUploadRequest => 132,
            TightClientMessage::FileUploadData => 133,
            TightClientMessage::FileDownloadCancel => 134,
            TightClientMessage::FileUploadFailed => 135,
            TightClientMessage::FileCreateDirectoryRequest => 136,
            TightClientMessage::EnableContinuousUpdates => 150,
            TightClientMessage::VideoRectangleSelection => 151,
            TightClientMessage::GiiClientMessage => 253,
        }
    }

    fn vendor(&self) -> &[u8; 4] {
        match self {
            TightClientMessage::FileListRequest
            | TightClientMessage::FileDownloadRequest
            | TightClientMessage::FileUploadRequest
            | TightClientMessage::FileUploadData
            | TightClientMessage::FileDownloadCancel
            | TightClientMessage::FileUploadFailed
            | TightClientMessage::FileCreateDirectoryRequest
            | TightClientMessage::EnableContinuousUpdates
            | TightClientMessage::VideoRectangleSelection => TGHT_VENDOR,
            TightClientMessage::GiiClientMessage => GGI_VENDOR,
        }
    }

    fn signature(&self) -> &[u8; 8] {
        match self {
            TightClientMessage::FileListRequest => FILE_LIST_REQUEST_SIGNATURE,
            TightClientMessage::FileDownloadRequest => FILE_DOWNLOAD_REQUEST_SIGNATURE,
            TightClientMessage::FileUploadRequest => FILE_UPLOAD_REQUEST_SIGNATURE,
            TightClientMessage::FileUploadData => FILE_UPLOAD_DATA_SIGNATURE,
            TightClientMessage::FileDownloadCancel => FILE_DOWNLOAD_CANCEL_SIGNATURE,
            TightClientMessage::FileUploadFailed => FILE_UPLOAD_FAILED_SIGNATURE,
            TightClientMessage::FileCreateDirectoryRequest => FILE_CREATE_DIRECTORY_REQUEST_SIGNATURE,
            TightClientMessage::EnableContinuousUpdates => ENABLE_CONTINUOUS_UPDATES_SIGNATURE,
            TightClientMessage::VideoRectangleSelection => VIDEO_RECTANGLE_SELECTION_SIGNATURE,
            TightClientMessage::GiiClientMessage => GII_CLIENT_MESSAGE_SIGNATURE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum TightEncoding {
    Raw,
    CopyRect,
    Rre,
    CoRre,
    Hextile,
    ZLib,
    Tight,
    ZLibHex,
    JPEGQualityLevel,
    DesktopSize,
    LastRect,
    PointerPosition,
    Cursor,
    XCursor,
    CompressionLevel,
    Gii,
    JPEGFineGrainedQualityLevel,
    JPEGSubsamplingLevel,
}

impl TightEncoding {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    fn try_from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Result<Self, Error> {
        match (code, vendor, signature) {
            (0, STDV_VENDOR, RAW_ENCODING_SIGNATURE) => Ok(Self::Raw),
            (1, STDV_VENDOR, COPYRECT_ENCODING_SIGNATURE) => Ok(Self::CopyRect),
            (2, STDV_VENDOR, RRE_ENCODING_SIGNATURE) => Ok(Self::Rre),
            (4, STDV_VENDOR, CORRE_ENCODING_SIGNATURE) => Ok(Self::CoRre),
            (5, STDV_VENDOR, HEXTILE_ENCODING_SIGNATURE) => Ok(Self::Hextile),
            (6, TRDV_VENDOR, ZLIB_ENCODING_SIGNATURE) => Ok(Self::ZLib),
            (7, TGHT_VENDOR, TIGHT_ENCODING_SIGNATURE) => Ok(Self::Tight),
            (8, TRDV_VENDOR, ZLIBHEX_ENCODING_SIGNATURE) => Ok(Self::ZLibHex),
            (-32, TGHT_VENDOR, JPEG_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::JPEGQualityLevel),
            (-223, TGHT_VENDOR, DESKTOP_SIZE_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::DesktopSize),
            (-224, TGHT_VENDOR, LASTRECT_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::LastRect),
            (-232, TGHT_VENDOR, POINTER_POSITION_SIGNATURE) => Ok(Self::PointerPosition),
            (-239, TGHT_VENDOR, CURSOR_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::Cursor),
            (-240, TGHT_VENDOR, X_CURSOR_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::XCursor),
            (-256, TGHT_VENDOR, COMPRESSION_LEVEL_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::CompressionLevel),
            (-305, GGI_VENDOR, GII_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::Gii),
            (-512, TRBO_VENDOR, JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE) => {
                Ok(Self::JPEGFineGrainedQualityLevel)
            }
            (-768, TRBO_VENDOR, JPEG_SUBSAMPLING_LEVEL_PSEUDO_ENCODING_SIGNATURE) => Ok(Self::JPEGSubsamplingLevel),
            _ => Err(Error::InvalidMessage {
                name: "Encoding",
                field: "encoding",
                reason: "unknown encoding value",
            }),
        }
    }

    fn code(&self) -> i32 {
        match self {
            TightEncoding::Raw => 0,
            TightEncoding::CopyRect => 1,
            TightEncoding::Rre => 2,
            TightEncoding::CoRre => 4,
            TightEncoding::Hextile => 5,
            TightEncoding::ZLib => 6,
            TightEncoding::Tight => 7,
            TightEncoding::ZLibHex => 8,
            TightEncoding::JPEGQualityLevel => -32,
            TightEncoding::DesktopSize => -223,
            TightEncoding::LastRect => -224,
            TightEncoding::PointerPosition => -232,
            TightEncoding::Cursor => -239,
            TightEncoding::XCursor => -240,
            TightEncoding::CompressionLevel => -256,
            TightEncoding::Gii => -305,
            TightEncoding::JPEGFineGrainedQualityLevel => -512,
            TightEncoding::JPEGSubsamplingLevel => -768,
        }
    }

    fn vendor(&self) -> &[u8; 4] {
        match self {
            TightEncoding::Raw
            | TightEncoding::CopyRect
            | TightEncoding::Rre
            | TightEncoding::CoRre
            | TightEncoding::Hextile => STDV_VENDOR,
            TightEncoding::ZLib | TightEncoding::ZLibHex => TRDV_VENDOR,
            TightEncoding::Tight
            | TightEncoding::JPEGQualityLevel
            | TightEncoding::DesktopSize
            | TightEncoding::LastRect
            | TightEncoding::PointerPosition
            | TightEncoding::Cursor
            | TightEncoding::XCursor
            | TightEncoding::CompressionLevel => TGHT_VENDOR,
            TightEncoding::Gii => GGI_VENDOR,
            TightEncoding::JPEGFineGrainedQualityLevel | TightEncoding::JPEGSubsamplingLevel => TRBO_VENDOR,
        }
    }

    fn signature(&self) -> &[u8; 8] {
        match self {
            TightEncoding::Raw => RAW_ENCODING_SIGNATURE,
            TightEncoding::CopyRect => COPYRECT_ENCODING_SIGNATURE,
            TightEncoding::Rre => RRE_ENCODING_SIGNATURE,
            TightEncoding::CoRre => CORRE_ENCODING_SIGNATURE,
            TightEncoding::Hextile => HEXTILE_ENCODING_SIGNATURE,
            TightEncoding::ZLib => ZLIB_ENCODING_SIGNATURE,
            TightEncoding::Tight => TIGHT_ENCODING_SIGNATURE,
            TightEncoding::ZLibHex => ZLIBHEX_ENCODING_SIGNATURE,
            TightEncoding::JPEGQualityLevel => JPEG_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::DesktopSize => DESKTOP_SIZE_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::LastRect => LASTRECT_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::PointerPosition => POINTER_POSITION_SIGNATURE,
            TightEncoding::Cursor => CURSOR_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::XCursor => X_CURSOR_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::CompressionLevel => COMPRESSION_LEVEL_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::Gii => GII_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::JPEGFineGrainedQualityLevel => JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE,
            TightEncoding::JPEGSubsamplingLevel => JPEG_SUBSAMPLING_LEVEL_PSEUDO_ENCODING_SIGNATURE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightServerInit<'a> {
    pub framebuffer_width: u16,
    pub framebuffer_height: u16,
    pub pixel_format: PixelFormat,
    pub name: VncStr<'a>,
    pub server_messages: Vec<TightServerMessage>,
    pub client_messages: Vec<TightClientMessage>,
    pub encodings: Vec<TightEncoding>,
}

impl TightServerInit<'_> {
    pub const MAIN_FIXED_PART_SIZE: usize = 2 /* width */ + 2 /* height */ + PixelFormat::SIZE /* pixel format */ + 4 /* name length */;
    pub const EXTENSION_FIXED_PART_SIZE: usize = 2 /* number of server messages */ + 2 /* number of client messages */ + 2 /* number of encodings */ + 2 /* padding */;
}

impl_pdu_borrowing!(TightServerInit, OwnedTightServerInit);

impl IntoOwned for TightServerInit<'_> {
    type Owned = OwnedTightServerInit;

    fn into_owned(self) -> Self::Owned {
        TightServerInit {
            name: self.name.into_owned(),
            ..self
        }
    }
}

impl StaticHint for TightServerInit<'_> {
    const HINT: &'static dyn Hint = &TightServerInitPduHint;
}

impl FindLength for TightServerInit<'_> {
    const FIXED_PART_SIZE: usize = Self::MAIN_FIXED_PART_SIZE + Self::EXTENSION_FIXED_PART_SIZE;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::MAIN_FIXED_PART_SIZE);

        let mut src = ReadCursor::new(bytes);

        src.advance(Self::MAIN_FIXED_PART_SIZE - 4);

        let name_length: usize = cast_length!(src.read_u32(), "name length")?;

        check_size!(in: src, size: name_length + Self::EXTENSION_FIXED_PART_SIZE);

        src.advance(name_length);

        let server_messages_count: usize = cast_length!(src.read_u16(), "server messages count")?;
        let client_messages_count: usize = cast_length!(src.read_u16(), "client messages count")?;
        let encodings_count: usize = cast_length!(src.read_u16(), "encodings count")?;

        Ok(Some(
            Self::FIXED_PART_SIZE
                + name_length
                + server_messages_count * TightServerMessage::FIXED_PART_SIZE
                + client_messages_count * TightClientMessage::FIXED_PART_SIZE
                + encodings_count * TightEncoding::FIXED_PART_SIZE,
        ))
    }
}

impl Encode for TightServerInit<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: Self::MAIN_FIXED_PART_SIZE + self.name.len());

        dst.write_u16(self.framebuffer_width);
        dst.write_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        encode_string!(dst, self.name, "name");

        ensure_size!(in: dst, size: Self::EXTENSION_FIXED_PART_SIZE);

        dst.write_u16(cast_length!(self.server_messages.len(), "server messages count")?);
        dst.write_u16(cast_length!(self.client_messages.len(), "client messages count")?);
        dst.write_u16(cast_length!(self.encodings.len(), "encodings count")?);

        Padding::<2>::write(dst);

        for message in &self.server_messages {
            dst.write_i32(message.code());
            dst.write_array(message.vendor());
            dst.write_array(message.signature());
        }

        for message in &self.client_messages {
            dst.write_i32(message.code());
            dst.write_array(message.vendor());
            dst.write_array(message.signature());
        }

        for encoding in &self.encodings {
            dst.write_i32(encoding.code());
            dst.write_array(encoding.vendor());
            dst.write_array(encoding.signature());
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
            + self.name.len()
            + self.server_messages.len() * TightServerMessage::FIXED_PART_SIZE
            + self.client_messages.len() * TightClientMessage::FIXED_PART_SIZE
            + self.encodings.len() * TightEncoding::FIXED_PART_SIZE
    }
}

impl<'a> Decode<'a> for TightServerInit<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_size!(in: src, size: Self::MAIN_FIXED_PART_SIZE);

        let framebuffer_width = src.read_u16();
        let framebuffer_height = src.read_u16();
        let pixel_format = PixelFormat::read(src)?;
        let name = decode_string!(src, "name");

        ensure_size!(in: src, size: Self::EXTENSION_FIXED_PART_SIZE);

        let server_messages_count: usize = cast_length!(src.read_u16(), "server messages count")?;
        let client_messages_count: usize = cast_length!(src.read_u16(), "client messages count")?;
        let encodings_count: usize = cast_length!(src.read_u16(), "encodings count")?;

        Padding::<2>::read(src);

        ensure_size!(in: src, size: server_messages_count * TightServerMessage::FIXED_PART_SIZE);

        let mut server_messages = Vec::with_capacity(server_messages_count * TightServerMessage::FIXED_PART_SIZE);
        for _ in 0..server_messages_count {
            server_messages.push(TightServerMessage::try_from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            )?);
        }

        ensure_size!(in: src, size: client_messages_count * TightClientMessage::FIXED_PART_SIZE);

        let mut client_messages = Vec::with_capacity(client_messages_count * TightClientMessage::FIXED_PART_SIZE);
        for _ in 0..client_messages_count {
            client_messages.push(TightClientMessage::try_from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            )?);
        }

        ensure_size!(in: src, size: encodings_count * TightEncoding::FIXED_PART_SIZE);

        let mut encodings = Vec::with_capacity(encodings_count * TightEncoding::FIXED_PART_SIZE);
        for _ in 0..encodings_count {
            encodings.push(TightEncoding::try_from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            )?);
        }

        Ok(Self {
            framebuffer_width,
            framebuffer_height,
            pixel_format,
            name,
            server_messages,
            client_messages,
            encodings,
        })
    }
}

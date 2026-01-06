use alloc::vec::Vec;
use core::any::Any;
use core::fmt::{Debug, Display, Formatter};

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, Padding, PixelFormat, ReadCursor, StaticHint, StaticName as _,
    VncStr, WriteCursor, cast_length, check_size, decode_string, encode_string, ensure_size, impl_pdu_borrowing,
};
use ironvnc_rfc6143_pdu::initialisation::ServerInit;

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

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightServerMessage(i32, [u8; 4], [u8; 8]);

impl TightServerMessage {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    pub const FILE_LIST_DATA: Self = Self(130, *TGHT_VENDOR, *FILE_LIST_DATA_SIGNATURE);
    pub const FILE_DOWNLOAD_DATA: Self = Self(131, *TGHT_VENDOR, *FILE_DOWNLOAD_DATA_SIGNATURE);
    pub const FILE_UPLOAD_CANCEL: Self = Self(132, *TGHT_VENDOR, *FILE_UPLOAD_CANCEL_SIGNATURE);
    pub const FILE_DOWNLOAD_FAILED: Self = Self(133, *TGHT_VENDOR, *FILE_DOWNLOAD_FAILED_SIGNATURE);
    pub const END_OF_CONTINUOUS_UPDATES: Self = Self(150, *TGHT_VENDOR, *END_OF_CONTINUOUS_UPDATES_SIGNATURE);
    pub const GII_SERVER_MESSAGE: Self = Self(253, *GGI_VENDOR, *GII_SERVER_MESSAGE_SIGNATURE);

    fn from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Self {
        Self(code, *vendor, *signature)
    }

    fn code(&self) -> i32 {
        self.0
    }

    fn vendor(&self) -> &[u8; 4] {
        &self.1
    }

    fn signature(&self) -> &[u8; 8] {
        &self.2
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::FILE_LIST_DATA => Some("FILE LIST DATA"),
            Self::FILE_DOWNLOAD_DATA => Some("FILE DOWNLOAD DATA"),
            Self::FILE_UPLOAD_CANCEL => Some("FILE UPLOAD CANCEL"),
            Self::FILE_DOWNLOAD_FAILED => Some("FILE DOWNLOAD FAILED"),
            Self::END_OF_CONTINUOUS_UPDATES => Some("END OF CONTINUOUS UPDATES"),
            Self::GII_SERVER_MESSAGE => Some("GII SERVER MESSAGE"),
            _ => None,
        }
    }
}

impl Debug for TightServerMessage {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightServerMessage {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name().unwrap_or("OTHER"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightClientMessage(i32, [u8; 4], [u8; 8]);

impl TightClientMessage {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    pub const FILE_LIST_REQUEST: Self = Self(130, *TGHT_VENDOR, *FILE_LIST_REQUEST_SIGNATURE);
    pub const FILE_DOWNLOAD_REQUEST: Self = Self(131, *TGHT_VENDOR, *FILE_DOWNLOAD_REQUEST_SIGNATURE);
    pub const FILE_UPLOAD_REQUEST: Self = Self(132, *TGHT_VENDOR, *FILE_UPLOAD_REQUEST_SIGNATURE);
    pub const FILE_UPLOAD_DATA: Self = Self(133, *TGHT_VENDOR, *FILE_UPLOAD_DATA_SIGNATURE);
    pub const FILE_DOWNLOAD_CANCEL: Self = Self(134, *TGHT_VENDOR, *FILE_DOWNLOAD_CANCEL_SIGNATURE);
    pub const FILE_UPLOAD_FAILED: Self = Self(135, *TGHT_VENDOR, *FILE_UPLOAD_FAILED_SIGNATURE);
    pub const FILE_CREATE_DIRECTORY_REQUEST: Self = Self(136, *TGHT_VENDOR, *FILE_CREATE_DIRECTORY_REQUEST_SIGNATURE);
    pub const ENABLE_CONTINUOUS_UPDATES: Self = Self(150, *TGHT_VENDOR, *ENABLE_CONTINUOUS_UPDATES_SIGNATURE);
    pub const VIDEO_RECTANGLE_SELECTION: Self = Self(151, *TGHT_VENDOR, *VIDEO_RECTANGLE_SELECTION_SIGNATURE);
    pub const GII_CLIENT_MESSAGE: Self = Self(253, *GGI_VENDOR, *GII_CLIENT_MESSAGE_SIGNATURE);

    fn from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Self {
        Self(code, *vendor, *signature)
    }

    fn code(&self) -> i32 {
        self.0
    }

    fn vendor(&self) -> &[u8; 4] {
        &self.1
    }

    fn signature(&self) -> &[u8; 8] {
        &self.2
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::FILE_LIST_REQUEST => Some("FILE LIST REQUEST"),
            Self::FILE_DOWNLOAD_REQUEST => Some("FILE DOWNLOAD REQUEST"),
            Self::FILE_UPLOAD_REQUEST => Some("FILE UPLOAD REQUEST"),
            Self::FILE_UPLOAD_DATA => Some("FILE UPLOAD DATA"),
            Self::FILE_DOWNLOAD_CANCEL => Some("FILE DOWNLOAD CANCEL"),
            Self::FILE_UPLOAD_FAILED => Some("FILE UPLOAD FAILED"),
            Self::FILE_CREATE_DIRECTORY_REQUEST => Some("FILE CREATE DIRECTORY REQUEST"),
            Self::ENABLE_CONTINUOUS_UPDATES => Some("ENABLE CONTINUOUS UPDATES"),
            Self::VIDEO_RECTANGLE_SELECTION => Some("VIDEO RECTANGLE SELECTION"),
            Self::GII_CLIENT_MESSAGE => Some("GII CLIENT MESSAGE"),
            _ => None,
        }
    }
}

impl Debug for TightClientMessage {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightClientMessage {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name().unwrap_or("OTHER"))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct TightEncoding(i32, [u8; 4], [u8; 8]);

impl TightEncoding {
    const FIXED_PART_SIZE: usize = 4 /* code */ + 4 /* vendor */ + 8 /* signature */;

    pub const RAW: Self = Self(0, *STDV_VENDOR, *RAW_ENCODING_SIGNATURE);
    pub const COPYRECT: Self = Self(1, *STDV_VENDOR, *COPYRECT_ENCODING_SIGNATURE);
    pub const RRE: Self = Self(2, *STDV_VENDOR, *RRE_ENCODING_SIGNATURE);
    pub const CORRE: Self = Self(4, *STDV_VENDOR, *CORRE_ENCODING_SIGNATURE);
    pub const HEXTILE: Self = Self(5, *STDV_VENDOR, *HEXTILE_ENCODING_SIGNATURE);
    pub const ZLIB: Self = Self(6, *TRDV_VENDOR, *ZLIB_ENCODING_SIGNATURE);
    pub const TIGHT: Self = Self(7, *TGHT_VENDOR, *TIGHT_ENCODING_SIGNATURE);
    pub const ZLIBHEX: Self = Self(8, *TRDV_VENDOR, *ZLIBHEX_ENCODING_SIGNATURE);
    pub const JPEG_QUALITY_LEVEL: Self = Self(-32, *TGHT_VENDOR, *JPEG_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE);
    pub const DESKTOP_SIZE: Self = Self(-223, *TGHT_VENDOR, *DESKTOP_SIZE_PSEUDO_ENCODING_SIGNATURE);
    pub const LASTRECT: Self = Self(-224, *TGHT_VENDOR, *LASTRECT_PSEUDO_ENCODING_SIGNATURE);
    pub const POINTER_POSITION: Self = Self(-232, *TGHT_VENDOR, *POINTER_POSITION_SIGNATURE);
    pub const CURSOR: Self = Self(-239, *TGHT_VENDOR, *CURSOR_PSEUDO_ENCODING_SIGNATURE);
    pub const X_CURSOR: Self = Self(-240, *TGHT_VENDOR, *X_CURSOR_PSEUDO_ENCODING_SIGNATURE);
    pub const COMPRESSION_LEVEL: Self = Self(-256, *TGHT_VENDOR, *COMPRESSION_LEVEL_PSEUDO_ENCODING_SIGNATURE);
    pub const GII: Self = Self(-305, *GGI_VENDOR, *GII_PSEUDO_ENCODING_SIGNATURE);
    pub const JPEG_FINE_GRAINED_QUALITY_LEVEL: Self = Self(
        -512,
        *TRBO_VENDOR,
        *JPEG_FINE_GRAINED_QUALITY_LEVEL_PSEUDO_ENCODING_SIGNATURE,
    );
    pub const JPEG_SUBSAMPLING_LEVEL: Self =
        Self(-768, *TRBO_VENDOR, *JPEG_SUBSAMPLING_LEVEL_PSEUDO_ENCODING_SIGNATURE);

    fn from(code: i32, vendor: &[u8; 4], signature: &[u8; 8]) -> Self {
        Self(code, *vendor, *signature)
    }

    fn code(&self) -> i32 {
        self.0
    }

    fn vendor(&self) -> &[u8; 4] {
        &self.1
    }

    fn signature(&self) -> &[u8; 8] {
        &self.2
    }

    fn name(self) -> Option<&'static str> {
        match self {
            Self::RAW => Some("RAW"),
            Self::COPYRECT => Some("COPYRECT"),
            Self::RRE => Some("RRE"),
            Self::CORRE => Some("CORRE"),
            Self::HEXTILE => Some("HEXTILE"),
            Self::ZLIB => Some("ZLIB"),
            Self::TIGHT => Some("TIGHT"),
            Self::ZLIBHEX => Some("ZLIBHEX"),
            Self::JPEG_QUALITY_LEVEL => Some("JPEG_QUALITY_LEVEL"),
            Self::DESKTOP_SIZE => Some("DESKTOP_SIZE"),
            Self::LASTRECT => Some("LASTRECT"),
            Self::POINTER_POSITION => Some("POINTER_POSITION"),
            Self::CURSOR => Some("CURSOR"),
            Self::X_CURSOR => Some("X_CURSOR"),
            Self::COMPRESSION_LEVEL => Some("COMPRESSION_LEVEL"),
            Self::GII => Some("GII"),
            Self::JPEG_FINE_GRAINED_QUALITY_LEVEL => Some("JPEG_FINE_GRAINED_QUALITY_LEVEL"),
            Self::JPEG_SUBSAMPLING_LEVEL => Some("JPEG_SUBSAMPLING_LEVEL"),
            _ => None,
        }
    }
}

impl Debug for TightEncoding {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        <Self as Display>::fmt(self, f)
    }
}

impl Display for TightEncoding {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.name().unwrap_or("OTHER"))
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

impl ServerInit for TightServerInit<'_> {
    fn framebuffer_width(&self) -> u16 {
        self.framebuffer_width
    }

    fn framebuffer_height(&self) -> u16 {
        self.framebuffer_height
    }

    fn pixel_format(&self) -> PixelFormat {
        self.pixel_format
    }

    fn name(&self) -> &VncStr<'_> {
        &self.name
    }

    fn boxed_clone(&self) -> Box<dyn ServerInit> {
        Box::new(self.clone().into_owned())
    }

    fn into_any_owned(self: Box<Self>) -> Box<dyn Any> {
        Box::new(self.into_owned())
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
        check_size!(in: src, size: name_length);
        src.advance(name_length);

        check_size!(in: src, size: Self::EXTENSION_FIXED_PART_SIZE);

        let server_messages_count = usize::from(src.read_u16());
        let client_messages_count = usize::from(src.read_u16());
        let encodings_count = usize::from(src.read_u16());

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`main_part` max value is
            3_145_712 (32 + u16::MAX * 16 + u16::MAX * 16 + u16::MAX * 16) which can't overflow usize
        "
        )]
        let main_part = Self::FIXED_PART_SIZE
            + server_messages_count * TightServerMessage::FIXED_PART_SIZE
            + client_messages_count * TightClientMessage::FIXED_PART_SIZE
            + encodings_count * TightEncoding::FIXED_PART_SIZE;

        let Some(frame_length) = main_part.checked_add(name_length) else {
            return Err(Error::FieldTooBig {
                name: Self::NAME,
                field: "name_length",
            });
        };

        Ok(Some(frame_length))
    }
}

impl Encode for TightServerInit<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: Self::MAIN_FIXED_PART_SIZE);

        dst.write_u16(self.framebuffer_width);
        dst.write_u16(self.framebuffer_height);

        self.pixel_format.write(dst);

        ensure_size!(in: dst, size: self.name.len());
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
        let frame_length = Self::FIXED_PART_SIZE
            .saturating_add(self.name.len())
            .saturating_add(
                self.server_messages
                    .len()
                    .saturating_mul(TightServerMessage::FIXED_PART_SIZE),
            )
            .saturating_add(
                self.client_messages
                    .len()
                    .saturating_mul(TightClientMessage::FIXED_PART_SIZE),
            )
            .saturating_add(self.encodings.len().saturating_mul(TightEncoding::FIXED_PART_SIZE));
        debug_assert_ne!(frame_length, usize::MAX);
        frame_length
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

        let server_messages_count = usize::from(src.read_u16());
        let client_messages_count = usize::from(src.read_u16());
        let encodings_count = usize::from(src.read_u16());

        Padding::<2>::read(src);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`server_messages_size` max value is 1_048_560 which can't overflow usize"
        )]
        let server_messages_size = server_messages_count * TightServerMessage::FIXED_PART_SIZE;
        ensure_size!(in: src, size: server_messages_size);

        let mut server_messages = Vec::with_capacity(server_messages_count);
        for _ in 0..server_messages_count {
            server_messages.push(TightServerMessage::from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            ));
        }

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`client_messages_size` max value is 1_048_560 which can't overflow usize"
        )]
        let client_messages_size = client_messages_count * TightClientMessage::FIXED_PART_SIZE;
        ensure_size!(in: src, size: client_messages_size);

        let mut client_messages = Vec::with_capacity(client_messages_count);
        for _ in 0..client_messages_count {
            client_messages.push(TightClientMessage::from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            ));
        }

        #[expect(
            clippy::arithmetic_side_effects,
            reason = "`encodings_size` max value is 1_048_560 which can't overflow usize"
        )]
        let encodings_size = encodings_count * TightEncoding::FIXED_PART_SIZE;
        ensure_size!(in: src, size: encodings_size);

        let mut encodings = Vec::with_capacity(encodings_count);
        for _ in 0..encodings_count {
            encodings.push(TightEncoding::from(
                src.read_i32(),
                &src.read_array::<4>(),
                &src.read_array::<8>(),
            ));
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

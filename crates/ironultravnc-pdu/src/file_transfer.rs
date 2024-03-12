use ironvnc_core::{
    cast_int, check_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_pod, BodyFindLength, DecodeBody,
    EncodeBody, Error, GetHint, Hint, ReadCursor, StaticName, TypeTag, WriteCursor,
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
    const ABORT: Self = Self(7);
    const SESSION_START: Self = Self(15);
    const SESSION_END: Self = Self(16);
}

#[derive(Debug, Copy, Clone)]
pub enum UltraFileTransferHint {
    Abort,
    SessionStart,
    SessionEnd,
}

impl Hint for UltraFileTransferHint {
    fn as_str(&self) -> &'static str {
        match &self {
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
#[derive(Debug, Copy, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum UltraFileTransfer {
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

impl_pdu_pod!(UltraFileTransfer);

impl GetHint for UltraFileTransfer {
    fn hint(&self) -> &'static dyn Hint {
        match &self {
            UltraFileTransfer::Abort { .. } => &UltraFileTransferHint::Abort,
            UltraFileTransfer::SessionStart => &UltraFileTransferHint::SessionStart,
            UltraFileTransfer::SessionEnd => &UltraFileTransferHint::SessionEnd,
        }
    }
}

impl TypeTag for UltraFileTransfer {
    const MESSAGE_TYPE: u8 = 7;
}

impl BodyFindLength for UltraFileTransfer {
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

impl<'de> DecodeBody<'de> for UltraFileTransfer {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        let content_type = ContentType(src.read_u8());

        let content_param = src.read_u16();
        let size = src.read_u32();
        let length: usize = cast_int!(src.read_u32(), Self::NAME, "length")?;

        ensure_size!(in: src, size: length);
        let _data = src.read_slice(length);

        match content_type {
            ContentType::ABORT => Ok(Self::Abort {
                permission: size,
                version: content_param,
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

impl EncodeBody for UltraFileTransfer {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_body_fixed_part_size!(in: dst);

        let content_type;
        let content_param;
        let size;
        let length = 0;

        match &self {
            UltraFileTransfer::Abort { permission, version } => {
                content_type = ContentType::ABORT;
                content_param = *version;
                size = *permission;
            }
            UltraFileTransfer::SessionStart => {
                content_type = ContentType::SESSION_START;
                content_param = 0;
                size = 0;
            }
            UltraFileTransfer::SessionEnd => {
                content_type = ContentType::SESSION_END;
                content_param = 0;
                size = 0;
            }
        }

        dst.write_u8(content_type.0);
        dst.write_u16(content_param);
        dst.write_u32(size);
        dst.write_u32(length);

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE
    }
}

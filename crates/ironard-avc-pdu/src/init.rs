use bitflags::bitflags;
use ironvnc_core::{
    BodyFindLength, Decode, DecodeBody, Encode, EncodeBody, Encoding, EncodingId, Error, FindLength, GetHint, Hint,
    IntoOwned, Padding, PixelFormat, ReadCursor, Secret, StaticHint, StaticName, TypeTag, VncSlice, WriteCursor,
    cast_length, check_fixed_part_size, check_size, ensure_body_fixed_part_size, ensure_fixed_part_size, ensure_size,
    impl_pdu_borrowing,
};
use uuid::Uuid;

const AVC_SETTINGS_MESSAGE_TYPE: u16 = 1;
const AVC_ANSWER_MESSAGE_TYPE: u16 = 2;
const AVC_ERROR_MESSAGE_TYPE: u16 = 3;

pub const ARD_AVC_KEY_SIZE: usize = 46;

#[derive(Debug)]
pub enum ArdAvcHint {
    ArdAvcServerSettings,
    ArdAvcMediaStreamAnswer,
    ArdAvcServerMediaStreamError,
}

impl Hint for ArdAvcHint {
    fn as_str(&self) -> &'static str {
        match self {
            ArdAvcHint::ArdAvcServerSettings => "ArdAvcServerSettings",
            ArdAvcHint::ArdAvcMediaStreamAnswer => "ArdAvcMediaStreamAnswer",
            ArdAvcHint::ArdAvcServerMediaStreamError => "ArdAvcServerMediaStreamError",
        }
    }
}

#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArdAvc<'a> {
    Settings(ArdAvcServerSettings),
    AnswerMessage(ArdAvcMediaStreamAnswer<'a>),
    MediaStreamError(ArdAvcServerMediaStreamError),
}

impl Encoding for ArdAvc<'_> {
    const ID: EncodingId = EncodingId::ARD_AVC;
    const IS_PSEUDO: bool = false;
    const TAG_LENGTH: usize = 2;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_u16(cast_length!(data.len(), "length")?);
        dst.write_slice(data);

        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        check_size!(in: bytes, size: Self::TAG_LENGTH);

        let (tag, _) = bytes
            .split_first_chunk::<{ ArdAvc::TAG_LENGTH }>()
            .expect("`bytes` is checked to have at least Self::TAG_LENGTH bytes");

        let len: usize = usize::from(u16::from_be_bytes(*tag));

        Ok(Some(Self::TAG_LENGTH + len))
    }
}

impl_pdu_borrowing!(ArdAvc, OwnedArdAvc);

impl IntoOwned for ArdAvc<'_> {
    type Owned = OwnedArdAvc;

    fn into_owned(self) -> Self::Owned {
        match self {
            ArdAvc::Settings(settings) => ArdAvc::Settings(settings),
            ArdAvc::AnswerMessage(answer) => ArdAvc::AnswerMessage(answer.into_owned()),
            ArdAvc::MediaStreamError(error) => ArdAvc::MediaStreamError(error),
        }
    }
}

impl GetHint for ArdAvc<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            ArdAvc::Settings(_) => &ArdAvcHint::ArdAvcServerSettings,
            ArdAvc::AnswerMessage(_) => &ArdAvcHint::ArdAvcMediaStreamAnswer,
            ArdAvc::MediaStreamError(_) => &ArdAvcHint::ArdAvcServerMediaStreamError,
        }
    }
}

impl FindLength for ArdAvc<'_> {
    const FIXED_PART_SIZE: usize = 2 /* message type */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut cursor = ReadCursor::new(bytes);
        check_fixed_part_size!(in: cursor);

        let message_type = cursor.read_u16();
        let payload_length = match message_type {
            AVC_SETTINGS_MESSAGE_TYPE => ArdAvcServerSettings::find_frame_length(cursor.remaining())?,
            AVC_ANSWER_MESSAGE_TYPE => ArdAvcMediaStreamAnswer::find_frame_length(cursor.remaining())?,
            AVC_ERROR_MESSAGE_TYPE => ArdAvcServerMediaStreamError::find_frame_length(cursor.remaining())?,
            _ => {
                return Err(Error::InvalidMessage {
                    name: ArdAvc::NAME,
                    field: "message type",
                    reason: "unknown message type value",
                });
            }
        };

        let Some(payload_length) = payload_length else {
            return Ok(None);
        };

        Ok(Some(Self::FIXED_PART_SIZE + payload_length))
    }
}

impl Encode for ArdAvc<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        let message_type = match self {
            ArdAvc::Settings(_) => AVC_SETTINGS_MESSAGE_TYPE,
            ArdAvc::AnswerMessage(_) => AVC_ANSWER_MESSAGE_TYPE,
            ArdAvc::MediaStreamError(_) => AVC_ERROR_MESSAGE_TYPE,
        };

        dst.write_u16(message_type);

        match self {
            ArdAvc::Settings(settings) => {
                settings.encode_cursor(dst)?;
            }
            ArdAvc::AnswerMessage(answer) => {
                answer.encode_cursor(dst)?;
            }
            ArdAvc::MediaStreamError(error) => {
                error.encode_cursor(dst)?;
            }
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
            + match self {
                ArdAvc::Settings(settings) => settings.frame_length(),
                ArdAvc::AnswerMessage(answer) => answer.frame_length(),
                ArdAvc::MediaStreamError(error) => error.frame_length(),
            }
    }
}

impl<'a> Decode<'a> for ArdAvc<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_type = src.read_u16();
        match message_type {
            AVC_SETTINGS_MESSAGE_TYPE => Ok(Self::Settings(ArdAvcServerSettings::decode_cursor(src)?)),
            AVC_ANSWER_MESSAGE_TYPE => Ok(Self::AnswerMessage(ArdAvcMediaStreamAnswer::decode_cursor(src)?)),
            AVC_ERROR_MESSAGE_TYPE => Ok(Self::MediaStreamError(ArdAvcServerMediaStreamError::decode_cursor(
                src,
            )?)),
            _ => Err(Error::InvalidMessage {
                name: ArdAvc::NAME,
                field: "message type",
                reason: "unknown message type value",
            }),
        }
    }
}

bitflags! {
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    #[derive(Debug, Copy, Clone, PartialEq, Eq)]
    pub struct ArdAvcSettingsVideoFlags: u32 {
        const VIDEO_SUPPORTED = 1 << 0;
        const HDR_SUPPORTED = 1 << 1;

        const _ = !0;
    }
}

#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdAvcServerSettings {
    pub version: u16,
    pub flags: u32,
    pub audio_port: u16,
    pub audio_flags: u32,
    pub video_port: u16,
    pub video_flags: ArdAvcSettingsVideoFlags,
    pub video2_port: u16,
    pub video2_flags: ArdAvcSettingsVideoFlags,
    pub unknown: [u8; 9],
}

impl StaticName for ArdAvcServerSettings {
    const NAME: &'static str = "AvcServerSettings";
}

impl FindLength for ArdAvcServerSettings {
    const FIXED_PART_SIZE: usize = 1 /* version */ + 4 /* flags */ + 2 /* audio port */ + 4 /* audio flags */ + 2 /* video port */
        + 4 /* video flags */ + 4 /* video2 flags */ + 2 /* video2 port */ + 10 /* unknown */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdAvcServerSettings {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16(self.version);
        dst.write_u32(self.flags);
        dst.write_u16(self.audio_port);
        dst.write_u32(self.audio_flags);
        dst.write_u16(self.video_port);
        dst.write_u32(self.video_flags.bits());
        dst.write_u16(self.video2_port);
        dst.write_u32(self.video2_flags.bits());
        dst.write_array(&self.unknown);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for ArdAvcServerSettings {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let version = src.read_u16();
        let flags = src.read_u32();
        let audio_port = src.read_u16();
        let audio_flags = src.read_u32();
        let video_port = src.read_u16();
        let video_flags = ArdAvcSettingsVideoFlags::from_bits_retain(src.read_u32());
        let video2_port = src.read_u16();
        let video2_flags = ArdAvcSettingsVideoFlags::from_bits_retain(src.read_u32());
        let unknown = src.read_array::<9>();

        Ok(Self {
            version,
            flags,
            audio_port,
            audio_flags,
            video_port,
            video_flags,
            video2_flags,
            video2_port,
            unknown,
        })
    }
}

#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct ArdAvcServerMediaStreamError {
    pub message_flags: u16,
    pub error_type: u16,
    pub error_subcode: u16,
}

impl StaticName for ArdAvcServerMediaStreamError {
    const NAME: &'static str = "AvcServerMediaStreamError";
}

impl FindLength for ArdAvcServerMediaStreamError {
    const FIXED_PART_SIZE: usize = 2 /* message flags */ + 2 /* error type */ + 2 /* error subcode */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdAvcServerMediaStreamError {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);

        dst.write_u16(self.message_flags);
        dst.write_u16(self.error_type);
        dst.write_u16(self.error_subcode);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Decode<'_> for ArdAvcServerMediaStreamError {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let message_flags = src.read_u16();
        let error_type = src.read_u16();
        let error_subcode = src.read_u16();

        Ok(Self {
            message_flags,
            error_type,
            error_subcode,
        })
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ArdAvcMediaStreamAnswerFlags: u32 {
        const VIDEO_SUPPORTS_60FPS = 1;
        const VIDEO2_SUPPORTS_60FPS = 1 << 1;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdAvcMediaStreamAnswer<'a> {
    pub version: u16,
    pub message_flags: ArdAvcMediaStreamAnswerFlags,
    pub audio_stream: VncSlice<'a>,
    pub video_stream: VncSlice<'a>,
    pub video2_stream: VncSlice<'a>,
}

impl StaticName for ArdAvcMediaStreamAnswer<'_> {
    const NAME: &'static str = "AvcMediaStreamAnswer";
}

impl FindLength for ArdAvcMediaStreamAnswer<'_> {
    const FIXED_PART_SIZE: usize = 2 /* version */ + 4 /* message flags */ + 2 /* audio stream size */ + 2 /* video stream size */ + 2 /* video2 stream size */ + 4 /* padding */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        let _version = src.read_u16();
        let _message_flags = src.read_u32();

        let audio_stream_size = usize::from(src.read_u16());
        let video_stream_size = usize::from(src.read_u16());
        let video2_stream_size = usize::from(src.read_u16());

        Ok(Some(
            Self::FIXED_PART_SIZE + audio_stream_size + video_stream_size + video2_stream_size,
        ))
    }
}

impl Encode for ArdAvcMediaStreamAnswer<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(self.version);
        dst.write_u32(self.message_flags.bits());

        dst.write_u16(cast_length!(self.audio_stream.len(), "audio stream length")?);
        dst.write_u16(cast_length!(self.video_stream.len(), "video stream length")?);
        dst.write_u16(cast_length!(self.video2_stream.len(), "video2 stream length")?);
        Padding::<4>::write(dst);

        dst.write_slice(&self.audio_stream);
        dst.write_slice(&self.video_stream);
        dst.write_slice(&self.video2_stream);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.audio_stream.len() + self.video_stream.len() + self.video2_stream.len()
    }
}

impl<'a> Decode<'a> for ArdAvcMediaStreamAnswer<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let version = src.read_u16();
        let message_flags = src.read_u32();

        let message_flags = ArdAvcMediaStreamAnswerFlags::from_bits_retain(message_flags);

        let audio_stream_size = usize::from(src.read_u16());
        let video_stream_size = usize::from(src.read_u16());
        let video2_stream_size = usize::from(src.read_u16());
        Padding::<4>::read(src);

        ensure_size!(in: src, size: audio_stream_size + video_stream_size + video2_stream_size);

        let audio_stream = src.read_slice(audio_stream_size);
        let video_stream = src.read_slice(video_stream_size);
        let video2_stream = src.read_slice(video2_stream_size);

        Ok(Self {
            version,
            message_flags,
            audio_stream: audio_stream.into(),
            video_stream: video_stream.into(),
            video2_stream: video2_stream.into(),
        })
    }
}

impl IntoOwned for ArdAvcMediaStreamAnswer<'_> {
    type Owned = ArdAvcMediaStreamAnswer<'static>;

    fn into_owned(self) -> Self::Owned {
        ArdAvcMediaStreamAnswer {
            audio_stream: self.audio_stream.into_owned(),
            video_stream: self.video_stream.into_owned(),
            video2_stream: self.video2_stream.into_owned(),
            ..self
        }
    }
}

#[derive(Debug)]
pub struct ArdAvcSettingsResponseHint;

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd)]
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub struct ArdAvcSettingsResponseFlags: u32 {
        const ENABLE_60_FPS = 1 << 0;
        const DONT_SEND_CURSOR = 1 << 1;
        const APPLE_REMOTE_DESKTOP_CLIENT = 1 << 2;

        const _ = !0;
    }
}

impl Hint for ArdAvcSettingsResponseHint {
    fn as_str(&self) -> &'static str {
        "ArdAvcSettingsResponse"
    }
}

#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdAvcSettingsResponse<'a> {
    pub unknown: u16, // is it a version? Viewer always sets it to 0x03.
    pub flags: ArdAvcSettingsResponseFlags,
    pub session_id: Uuid,
    pub audio_encryption_key_viewer_server: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    pub audio_encryption_key_server_viewer: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    pub audio_stream_offer: VncSlice<'a>,
    pub video_encryption_key_viewer_server: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    pub video_encryption_key_server_viewer: Secret<[u8; ARD_AVC_KEY_SIZE]>,
    pub video_stream_1_offer: VncSlice<'a>,
}

impl StaticHint for ArdAvcSettingsResponse<'_> {
    const HINT: &'static dyn Hint = &ArdAvcSettingsResponseHint;
}

impl TypeTag for ArdAvcSettingsResponse<'_> {
    const MESSAGE_TYPE: u8 = 0x1c;
}

impl BodyFindLength for ArdAvcSettingsResponse<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* message length */ + 2 /* three unknown */ + 4 /* flags */ +
        2 /* audio stream offer length */ + 2 /* video stream 1 offer length */ + 2 /* video stream 2 offer length */
        + 4 /* padding */ + 16 /* session UUID */ +
        46 /* audio encryption key viewer -> server */ +
        46 /* audio encryption key server -> viewer */ +
        46 /* video encryption key viewer -> server */ +
        46 /* video encryption key server -> viewer */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        let mut cursor = ReadCursor::new(bytes);
        check_size!(in: cursor, size: 3);

        Padding::<1>::read(&mut cursor);

        let message_length = usize::from(cursor.read_u16()) + 1 /* padding */ + 2 /* the message length itself */;

        Ok(Some(message_length))
    }
}

impl<'a> DecodeBody<'a> for ArdAvcSettingsResponse<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);
        let message_length = usize::from(src.read_u16());
        ensure_size!(in: src, size: message_length);

        if message_length == 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "message length",
                reason: "message length is zero",
            });
        }

        let unknown = src.read_u16();

        let flags = ArdAvcSettingsResponseFlags::from_bits_retain(src.read_u32());
        let audio_stream_offer_bplist_length = usize::from(src.read_u16());
        let video_stream_1_offer_bplist_length = usize::from(src.read_u16());
        let _video_stream_2_offer_bplist_length = usize::from(src.read_u16());

        Padding::<4>::read(src);

        let session_id = Uuid::from_slice(src.read_slice(16))
            .expect("can't panic as we pass exactly 16 bytes to construct the Uuid");
        let audio_encryption_key_viewer_server = Secret::new(src.read_array::<ARD_AVC_KEY_SIZE>());
        let audio_encryption_key_server_viewer = Secret::new(src.read_array::<ARD_AVC_KEY_SIZE>());

        ensure_size!(in: src, size: audio_stream_offer_bplist_length);
        let audio_stream_offer = VncSlice::from(src.read_slice(audio_stream_offer_bplist_length));

        let video_encryption_key_viewer_server = Secret::new(src.read_array::<ARD_AVC_KEY_SIZE>());
        let video_encryption_key_server_viewer = Secret::new(src.read_array::<ARD_AVC_KEY_SIZE>());
        ensure_size!(in: src, size: video_stream_1_offer_bplist_length);
        let video_stream_1_offer = VncSlice::from(src.read_slice(video_stream_1_offer_bplist_length));
        // TODO: support streaming from second screen
        // let video_stream_2_offer = VncSlice::from(src.read_slice(video_stream_2_offer_bplist_length));

        Ok(Self {
            unknown,
            flags,
            session_id,
            audio_encryption_key_viewer_server,
            audio_encryption_key_server_viewer,
            audio_stream_offer,
            video_encryption_key_viewer_server,
            video_encryption_key_server_viewer,
            video_stream_1_offer,
        })
    }
}

impl EncodeBody for ArdAvcSettingsResponse<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);
        let message_length: u16 = cast_length!(self.body_length(), "message length")?;
        dst.write_u16(message_length - 1 /* padding */ - 2 /* message length itself */);
        dst.write_u16(self.unknown);
        dst.write_u32(self.flags.bits());

        let audio_stream_offer_length = cast_length!(self.audio_stream_offer.len(), "audio stream offer length")?;
        let video_stream_1_offer_length = cast_length!(self.video_stream_1_offer.len(), "video stream offer length")?;
        let video_stream_2_offer_length = 0;
        dst.write_u16(audio_stream_offer_length);
        dst.write_u16(video_stream_1_offer_length);
        dst.write_u16(video_stream_2_offer_length);

        Padding::<4>::write(dst);

        dst.write_slice(self.session_id.as_bytes());

        dst.write_array(self.audio_encryption_key_viewer_server.as_ref());
        dst.write_array(self.audio_encryption_key_server_viewer.as_ref());
        dst.write_slice(self.audio_stream_offer.as_bytes());

        dst.write_array(self.video_encryption_key_viewer_server.as_ref());
        dst.write_array(self.video_encryption_key_server_viewer.as_ref());
        dst.write_slice(self.video_stream_1_offer.as_bytes());

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + self.audio_stream_offer.len() + self.video_stream_1_offer.len()
    }
}

impl_pdu_borrowing!(ArdAvcSettingsResponse, OwnedArdAvcSettingsResponse);

impl IntoOwned for ArdAvcSettingsResponse<'_> {
    type Owned = OwnedArdAvcSettingsResponse;

    fn into_owned(self) -> Self::Owned {
        OwnedArdAvcSettingsResponse {
            unknown: self.unknown,
            flags: self.flags,
            session_id: self.session_id,
            audio_encryption_key_viewer_server: self.audio_encryption_key_viewer_server,
            audio_encryption_key_server_viewer: self.audio_encryption_key_server_viewer,
            audio_stream_offer: self.audio_stream_offer.into_owned(),
            video_encryption_key_viewer_server: self.video_encryption_key_viewer_server,
            video_encryption_key_server_viewer: self.video_encryption_key_server_viewer,
            video_stream_1_offer: self.video_stream_1_offer.into_owned(),
        }
    }
}

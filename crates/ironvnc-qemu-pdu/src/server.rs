//! Server-to-client QEMU extension messages.

use core::fmt;

use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, GetHint, Hint, IntoOwned, ReadCursor, ServerPdu, StaticName as _,
    TypeTag, VncSlice, WriteCursor, cast_length, ensure_size, impl_pdu_borrowing,
};

use crate::QEMU_MESSAGE_TYPE;

const AUDIO_SUBTYPE: u8 = 1;
const AUDIO_END: u16 = 0;
const AUDIO_BEGIN: u16 = 1;
const AUDIO_DATA: u16 = 2;

/// The maximum audio-data chunk accepted from a QEMU server.
///
/// QEMU does not define a protocol maximum. This bound matches FreeVNC and
/// prevents a hostile peer from forcing an excessive frame-buffer allocation.
pub const MAX_AUDIO_DATA_LENGTH: u32 = 16 * 1024 * 1024;

/// A server-to-client QEMU extension message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QemuServerMessage<'a> {
    /// The server is beginning an audio stream.
    AudioBegin,
    /// The server has ended an audio stream.
    AudioEnd,
    /// A length-prefixed chunk of audio data.
    AudioData(VncSlice<'a>),
}

impl_pdu_borrowing!(QemuServerMessage, OwnedQemuServerMessage);

impl ServerPdu for QemuServerMessage<'_> {}

impl TypeTag for QemuServerMessage<'_> {
    const MESSAGE_TYPE: u8 = QEMU_MESSAGE_TYPE;
}

impl BodyFindLength for QemuServerMessage<'_> {
    const BODY_FIXED_PART_SIZE: usize = 1 /* subtype */ + 2 /* audio operation */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        if bytes.len() < Self::BODY_FIXED_PART_SIZE {
            return Ok(None);
        }

        if bytes[0] != AUDIO_SUBTYPE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown QEMU server subtype",
            });
        }

        match u16::from_be_bytes([bytes[1], bytes[2]]) {
            AUDIO_BEGIN | AUDIO_END => Ok(Some(Self::BODY_FIXED_PART_SIZE)),
            AUDIO_DATA => {
                const DATA_HEADER_SIZE: usize = 4;
                let Some(data_header_end) = Self::BODY_FIXED_PART_SIZE.checked_add(DATA_HEADER_SIZE) else {
                    return Err(Error::FieldTooBig {
                        name: Self::NAME,
                        field: "audio-data-header",
                    });
                };
                if bytes.len() < data_header_end {
                    return Ok(None);
                }

                let length = u32::from_be_bytes([bytes[3], bytes[4], bytes[5], bytes[6]]);
                if length > MAX_AUDIO_DATA_LENGTH {
                    return Err(Error::InvalidMessage {
                        name: Self::NAME,
                        field: "audio-data-length",
                        reason: "qemu audio data exceeds the maximum chunk size",
                    });
                }
                let length: usize = cast_length!(length, "QemuServerMessage", "audio-data-length")?;
                let body_length = data_header_end.checked_add(length).ok_or(Error::FieldTooBig {
                    name: Self::NAME,
                    field: "body-length",
                })?;
                Ok(Some(body_length))
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "audio-operation",
                reason: "unknown QEMU audio server operation",
            }),
        }
    }
}

impl EncodeBody for QemuServerMessage<'_> {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u8(AUDIO_SUBTYPE);
        match self {
            Self::AudioEnd => dst.write_u16(AUDIO_END),
            Self::AudioBegin => dst.write_u16(AUDIO_BEGIN),
            Self::AudioData(data) => {
                dst.write_u16(AUDIO_DATA);
                dst.write_u32(cast_length!(data.len(), "QemuServerMessage", "audio-data-length")?);
                dst.write_slice(data.as_bytes());
            }
        }
        Ok(())
    }

    fn body_length(&self) -> usize {
        match self {
            Self::AudioBegin | Self::AudioEnd => Self::BODY_FIXED_PART_SIZE,
            Self::AudioData(data) => Self::BODY_FIXED_PART_SIZE.saturating_add(4).saturating_add(data.len()),
        }
    }
}

impl<'a, 'de: 'a> DecodeBody<'de> for QemuServerMessage<'a> {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(in: src, size: Self::BODY_FIXED_PART_SIZE);
        if src.read_u8() != AUDIO_SUBTYPE {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown QEMU server subtype",
            });
        }

        match src.read_u16() {
            AUDIO_BEGIN => Ok(Self::AudioBegin),
            AUDIO_END => Ok(Self::AudioEnd),
            AUDIO_DATA => {
                ensure_size!(in: src, size: 4);
                let length = src.read_u32();
                if length > MAX_AUDIO_DATA_LENGTH {
                    return Err(Error::InvalidMessage {
                        name: Self::NAME,
                        field: "audio-data-length",
                        reason: "qemu audio data exceeds the maximum chunk size",
                    });
                }
                let length: usize = cast_length!(length, "QemuServerMessage", "audio-data-length")?;
                ensure_size!(in: src, size: length);
                Ok(Self::AudioData(VncSlice::from_slice(src.read_slice(length))))
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "audio-operation",
                reason: "unknown QEMU audio server operation",
            }),
        }
    }
}

impl IntoOwned for QemuServerMessage<'_> {
    type Owned = OwnedQemuServerMessage;

    fn into_owned(self) -> Self::Owned {
        match self {
            Self::AudioBegin => QemuServerMessage::AudioBegin,
            Self::AudioEnd => QemuServerMessage::AudioEnd,
            Self::AudioData(data) => QemuServerMessage::AudioData(data.into_owned()),
        }
    }
}

/// Runtime hint for [`QemuServerMessage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QemuServerMessageHint {
    /// Audio stream begin.
    AudioBegin,
    /// Audio stream end.
    AudioEnd,
    /// Audio data.
    AudioData,
}

impl Hint for QemuServerMessageHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::AudioBegin => "QemuAudioBegin",
            Self::AudioEnd => "QemuAudioEnd",
            Self::AudioData => "QemuAudioData",
        }
    }
}

impl fmt::Display for QemuServerMessageHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl GetHint for QemuServerMessage<'_> {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            Self::AudioBegin => &QemuServerMessageHint::AudioBegin,
            Self::AudioEnd => &QemuServerMessageHint::AudioEnd,
            Self::AudioData(_) => &QemuServerMessageHint::AudioData,
        }
    }
}

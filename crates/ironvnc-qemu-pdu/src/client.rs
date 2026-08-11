//! Client-to-server QEMU extension messages.

use core::fmt;

use ironvnc_core::{
    BodyFindLength, ClientPdu, DecodeBody, EncodeBody, Error, GetHint, Hint, ReadCursor, StaticName as _, TypeTag,
    WriteCursor, ensure_size, impl_pdu_pod,
};

use crate::{AudioChannels, AudioSampleFormat, QEMU_MESSAGE_TYPE};

const EXTENDED_KEY_EVENT_SUBTYPE: u8 = 0;
const AUDIO_SUBTYPE: u8 = 1;
const AUDIO_ENABLE: u16 = 0;
const AUDIO_DISABLE: u16 = 1;
const AUDIO_SET_FORMAT: u16 = 2;

/// Audio parameters selected by a [`QemuClientMessage::AudioSetFormat`] message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct QemuAudioFormat {
    /// Sample representation.
    pub sample_format: AudioSampleFormat,
    /// Number of channels.
    pub channels: AudioChannels,
    /// Sample frequency in hertz.
    pub frequency: u32,
}

impl QemuAudioFormat {
    /// The maximum frequency QEMU accepts for an audio stream.
    pub const MAX_FREQUENCY: u32 = 48_000;

    fn validate(&self) -> Result<(), Error> {
        if self.frequency > Self::MAX_FREQUENCY {
            return Err(Error::InvalidMessage {
                name: "QemuAudioFormat",
                field: "frequency",
                reason: "qemu supports frequencies up to 48000 Hz",
            });
        }

        Ok(())
    }
}

/// A client-to-server QEMU extension message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QemuClientMessage {
    /// An extended key event. QEMU uses the PC keycode in addition to the keysym.
    ExtendedKeyEvent {
        /// Whether the key is pressed (`true`) or released (`false`).
        down_flag: bool,
        /// X11 keysym.
        keysym: u32,
        /// PC keycode.
        keycode: u32,
    },
    /// Enables server audio transmission.
    AudioEnable,
    /// Disables server audio transmission.
    AudioDisable,
    /// Selects the audio stream format.
    AudioSetFormat(QemuAudioFormat),
}

impl_pdu_pod!(QemuClientMessage);

impl ClientPdu for QemuClientMessage {}

impl TypeTag for QemuClientMessage {
    const MESSAGE_TYPE: u8 = QEMU_MESSAGE_TYPE;
}

impl BodyFindLength for QemuClientMessage {
    const BODY_FIXED_PART_SIZE: usize = 1 /* subtype */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        if bytes.is_empty() {
            return Ok(None);
        }

        match bytes[0] {
            EXTENDED_KEY_EVENT_SUBTYPE => Ok(Some(1 + 2 + 4 + 4)),
            AUDIO_SUBTYPE => {
                if bytes.len() < 3 {
                    return Ok(None);
                }

                match u16::from_be_bytes([bytes[1], bytes[2]]) {
                    AUDIO_ENABLE | AUDIO_DISABLE => Ok(Some(1 + 2)),
                    AUDIO_SET_FORMAT => Ok(Some(1 + 2 + 1 + 1 + 4)),
                    _ => Err(Error::InvalidMessage {
                        name: Self::NAME,
                        field: "audio-operation",
                        reason: "unknown QEMU audio client operation",
                    }),
                }
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown QEMU client subtype",
            }),
        }
    }
}

impl EncodeBody for QemuClientMessage {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            Self::ExtendedKeyEvent {
                down_flag,
                keysym,
                keycode,
            } => {
                dst.write_u8(EXTENDED_KEY_EVENT_SUBTYPE);
                dst.write_u16(u16::from(*down_flag));
                dst.write_u32(*keysym);
                dst.write_u32(*keycode);
            }
            Self::AudioEnable => write_audio_operation(dst, AUDIO_ENABLE),
            Self::AudioDisable => write_audio_operation(dst, AUDIO_DISABLE),
            Self::AudioSetFormat(format) => {
                format.validate()?;
                dst.write_u8(AUDIO_SUBTYPE);
                dst.write_u16(AUDIO_SET_FORMAT);
                dst.write_u8(format.sample_format.to_wire());
                dst.write_u8(format.channels.to_wire());
                dst.write_u32(format.frequency);
            }
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        match self {
            Self::ExtendedKeyEvent { .. } => 1 + 2 + 4 + 4,
            Self::AudioEnable | Self::AudioDisable => 1 + 2,
            Self::AudioSetFormat(_) => 1 + 2 + 1 + 1 + 4,
        }
    }
}

impl<'de> DecodeBody<'de> for QemuClientMessage {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_size!(in: src, size: Self::BODY_FIXED_PART_SIZE);
        let subtype = src.read_u8();

        match subtype {
            EXTENDED_KEY_EVENT_SUBTYPE => {
                ensure_size!(in: src, size: 2 + 4 + 4);
                Ok(Self::ExtendedKeyEvent {
                    down_flag: src.read_u16() != 0,
                    keysym: src.read_u32(),
                    keycode: src.read_u32(),
                })
            }
            AUDIO_SUBTYPE => {
                ensure_size!(in: src, size: 2);
                match src.read_u16() {
                    AUDIO_ENABLE => Ok(Self::AudioEnable),
                    AUDIO_DISABLE => Ok(Self::AudioDisable),
                    AUDIO_SET_FORMAT => {
                        ensure_size!(in: src, size: 1 + 1 + 4);
                        let format = QemuAudioFormat {
                            sample_format: AudioSampleFormat::from_wire(src.read_u8())?,
                            channels: AudioChannels::from_wire(src.read_u8())?,
                            frequency: src.read_u32(),
                        };
                        format.validate()?;
                        Ok(Self::AudioSetFormat(format))
                    }
                    _ => Err(Error::InvalidMessage {
                        name: Self::NAME,
                        field: "audio-operation",
                        reason: "unknown QEMU audio client operation",
                    }),
                }
            }
            _ => Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "subtype",
                reason: "unknown QEMU client subtype",
            }),
        }
    }
}

fn write_audio_operation(dst: &mut WriteCursor<'_>, operation: u16) {
    dst.write_u8(AUDIO_SUBTYPE);
    dst.write_u16(operation);
}

/// Runtime hint for [`QemuClientMessage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QemuClientMessageHint {
    /// Extended key event.
    ExtendedKeyEvent,
    /// Enable audio.
    AudioEnable,
    /// Disable audio.
    AudioDisable,
    /// Set audio format.
    AudioSetFormat,
}

impl Hint for QemuClientMessageHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ExtendedKeyEvent => "QemuExtendedKeyEvent",
            Self::AudioEnable => "QemuAudioEnable",
            Self::AudioDisable => "QemuAudioDisable",
            Self::AudioSetFormat => "QemuAudioSetFormat",
        }
    }
}

impl fmt::Display for QemuClientMessageHint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl GetHint for QemuClientMessage {
    fn hint(&self) -> &'static dyn Hint {
        match self {
            Self::ExtendedKeyEvent { .. } => &QemuClientMessageHint::ExtendedKeyEvent,
            Self::AudioEnable => &QemuClientMessageHint::AudioEnable,
            Self::AudioDisable => &QemuClientMessageHint::AudioDisable,
            Self::AudioSetFormat(_) => &QemuClientMessageHint::AudioSetFormat,
        }
    }
}

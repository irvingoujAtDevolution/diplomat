#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

/// Client-to-server QEMU extension messages.
pub mod client;
/// QEMU framebuffer pseudo-encodings and capability negotiation types.
pub mod encoding;
/// Server-to-client QEMU extension messages.
pub mod server;

/// The RFB message type used for QEMU extension messages in both directions.
pub const QEMU_MESSAGE_TYPE: u8 = 255;

/// QEMU's supported audio sample formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioSampleFormat {
    /// Unsigned 8-bit samples.
    U8,
    /// Signed 8-bit samples.
    S8,
    /// Unsigned 16-bit samples.
    U16,
    /// Signed 16-bit samples.
    S16,
    /// Unsigned 32-bit samples.
    U32,
    /// Signed 32-bit samples.
    S32,
}

impl AudioSampleFormat {
    pub(crate) const fn to_wire(self) -> u8 {
        match self {
            Self::U8 => 0,
            Self::S8 => 1,
            Self::U16 => 2,
            Self::S16 => 3,
            Self::U32 => 4,
            Self::S32 => 5,
        }
    }

    pub(crate) fn from_wire(value: u8) -> Result<Self, ironvnc_core::Error> {
        match value {
            0 => Ok(Self::U8),
            1 => Ok(Self::S8),
            2 => Ok(Self::U16),
            3 => Ok(Self::S16),
            4 => Ok(Self::U32),
            5 => Ok(Self::S32),
            _ => Err(ironvnc_core::Error::InvalidMessage {
                name: "AudioSampleFormat",
                field: "sample-format",
                reason: "unknown QEMU audio sample format",
            }),
        }
    }
}

/// The QEMU audio channel counts supported by the protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AudioChannels {
    /// One audio channel.
    Mono,
    /// Two audio channels.
    Stereo,
}

impl AudioChannels {
    pub(crate) const fn to_wire(self) -> u8 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
        }
    }

    pub(crate) fn from_wire(value: u8) -> Result<Self, ironvnc_core::Error> {
        match value {
            1 => Ok(Self::Mono),
            2 => Ok(Self::Stereo),
            _ => Err(ironvnc_core::Error::InvalidMessage {
                name: "AudioChannels",
                field: "channels",
                reason: "qemu audio supports one or two channels",
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use ironvnc_core::{Decode as _, Encode as _, EncodingId, EncodingSet as _, FindLength as _, VncSlice};

    use crate::client::{QemuAudioFormat, QemuClientMessage};
    use crate::encoding::{PointerMotionMode, QemuEncodingSet, QemuLedState};
    use crate::server::QemuServerMessage;
    use crate::{AudioChannels, AudioSampleFormat};

    #[test]
    fn client_messages_use_qemu_wire_layout() {
        let key_event = QemuClientMessage::ExtendedKeyEvent {
            down_flag: true,
            keysym: 0x0000_ff0d,
            keycode: 0x0000_001c,
        };
        assert_eq!(
            key_event.encode_vec().unwrap(),
            [255, 0, 0, 1, 0, 0, 255, 13, 0, 0, 0, 28]
        );
        assert_eq!(QemuClientMessage::AudioEnable.encode_vec().unwrap(), [255, 1, 0, 0]);
        assert_eq!(QemuClientMessage::AudioDisable.encode_vec().unwrap(), [255, 1, 0, 1]);

        let format = QemuClientMessage::AudioSetFormat(QemuAudioFormat {
            sample_format: AudioSampleFormat::S16,
            channels: AudioChannels::Stereo,
            frequency: 48_000,
        });
        assert_eq!(format.encode_vec().unwrap(), [255, 1, 0, 2, 3, 2, 0, 0, 187, 128]);
        assert_eq!(
            QemuClientMessage::decode(&format.encode_vec().unwrap()).unwrap(),
            format
        );
    }

    #[test]
    fn server_audio_data_is_length_delimited() {
        let message = QemuServerMessage::AudioData(VncSlice::from_slice(&[1, 2, 3]));
        let encoded = message.encode_vec().unwrap();
        assert_eq!(encoded, [255, 1, 0, 2, 0, 0, 0, 3, 1, 2, 3]);
        assert_eq!(QemuServerMessage::find_frame_length(&encoded[..7]).unwrap(), None);
        assert_eq!(
            QemuServerMessage::find_frame_length(&encoded).unwrap(),
            Some(encoded.len())
        );
        assert_eq!(QemuServerMessage::decode(&encoded).unwrap(), message);
        assert_eq!(QemuServerMessage::AudioBegin.encode_vec().unwrap(), [255, 1, 0, 1]);
        assert_eq!(
            QemuServerMessage::decode(&[255, 1, 0, 0]).unwrap(),
            QemuServerMessage::AudioEnd
        );
    }

    #[test]
    fn invalid_audio_values_and_unknown_operations_are_rejected() {
        assert!(QemuClientMessage::decode(&[255, 1, 0, 2, 9, 2, 0, 0, 187, 128]).is_err());
        assert!(QemuClientMessage::decode(&[255, 1, 0, 2, 3, 3, 0, 0, 187, 128]).is_err());
        assert!(QemuClientMessage::decode(&[255, 1, 0, 2, 3, 2, 0, 1, 119, 0]).is_err());
        assert!(
            QemuClientMessage::AudioSetFormat(QemuAudioFormat {
                sample_format: AudioSampleFormat::S16,
                channels: AudioChannels::Stereo,
                frequency: QemuAudioFormat::MAX_FREQUENCY + 1,
            })
            .encode_vec()
            .is_err()
        );
        assert!(QemuServerMessage::decode(&[255, 1, 0, 9]).is_err());
        assert!(QemuServerMessage::find_frame_length(&[255, 1, 0, 2, 1, 0, 0, 1]).is_err());
        assert!(QemuServerMessage::decode(&[255, 1, 0, 2, 1, 0, 0, 1]).is_err());
    }

    #[test]
    fn pseudo_encoding_values_are_explicit() {
        assert_eq!(
            PointerMotionMode::from_x_position(0).unwrap(),
            PointerMotionMode::Relative
        );
        assert_eq!(
            PointerMotionMode::from_x_position(1).unwrap(),
            PointerMotionMode::Absolute
        );
        assert!(PointerMotionMode::from_x_position(2).is_err());

        let leds = QemuLedState::SCROLL_LOCK | QemuLedState::CAPS_LOCK;
        assert_eq!(leds.encode_vec().unwrap(), [5]);
        assert_eq!(QemuLedState::decode(&[5]).unwrap(), leds);

        assert_eq!(
            QemuEncodingSet.values(),
            [
                EncodingId::QEMU_POINTER_MOTION_CHANGE,
                EncodingId::QEMU_EXTENDED_KEY_EVENT,
                EncodingId::QEMU_AUDIO,
                EncodingId::QEMU_LED_STATE,
            ]
        );
    }
}

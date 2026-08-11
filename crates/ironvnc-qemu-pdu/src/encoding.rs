//! QEMU framebuffer pseudo-encodings.

use bitflags::bitflags;
use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, FindLength, PixelFormat, ReadCursor, StaticName, WriteCursor,
    define_encoding_set, ensure_fixed_part_size,
};

macro_rules! impl_zero_data_encoding {
    ($name:ident, $id:expr) => {
        impl Encoding for $name {
            const ID: EncodingId = $id;
            const IS_PSEUDO: bool = true;
            const TAG_LENGTH: usize = 0;

            fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
                dst.write_slice(data);
                Ok(())
            }

            fn find_data_length(_: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
                Ok(Some(0))
            }
        }
    };
}

define_encoding_set! {
    /// QEMU pseudo-encodings a client can advertise in an RFB `SetEncodings` message.
    pub struct QemuEncodingSet => enum QemuEncoding {
        PointerMotionChange,
        ExtendedKeyEvent,
        Audio,
        QemuLedState,
    }
}

/// The pointer-coordinate mode announced by a QEMU Pointer Motion Change
/// pseudo-rectangle. Its x-position carries this value; no encoding data follows
/// the rectangle header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerMotionMode {
    /// Pointer events use deltas from the previous pointer position.
    Relative,
    /// Pointer events use absolute framebuffer coordinates.
    Absolute,
}

impl PointerMotionMode {
    /// Decodes the x-position of a Pointer Motion Change pseudo-rectangle.
    ///
    /// # Errors
    ///
    /// Returns an error when the server sends a mode other than relative (0) or
    /// absolute (1).
    pub fn from_x_position(x_position: u16) -> Result<Self, Error> {
        match x_position {
            0 => Ok(Self::Relative),
            1 => Ok(Self::Absolute),
            _ => Err(Error::InvalidMessage {
                name: "PointerMotionMode",
                field: "x-position",
                reason: "unknown QEMU pointer motion mode",
            }),
        }
    }

    /// Encodes this mode for the x-position of a Pointer Motion Change pseudo-rectangle.
    pub const fn x_position(self) -> u16 {
        match self {
            Self::Relative => 0,
            Self::Absolute => 1,
        }
    }
}

/// QEMU Pointer Motion Change capability pseudo-encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointerMotionChange;

impl_zero_data_encoding!(PointerMotionChange, EncodingId::QEMU_POINTER_MOTION_CHANGE);

/// QEMU Extended Key Event capability pseudo-encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ExtendedKeyEvent;

impl_zero_data_encoding!(ExtendedKeyEvent, EncodingId::QEMU_EXTENDED_KEY_EVENT);

/// QEMU Audio capability pseudo-encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Audio;

impl_zero_data_encoding!(Audio, EncodingId::QEMU_AUDIO);

bitflags! {
    /// Lock-key state sent by the QEMU LED State pseudo-encoding.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct QemuLedState: u8 {
        /// Scroll Lock is active.
        const SCROLL_LOCK = 0x01;
        /// Num Lock is active.
        const NUM_LOCK = 0x02;
        /// Caps Lock is active.
        const CAPS_LOCK = 0x04;

        const _ = !0;
    }
}

impl StaticName for QemuLedState {
    const NAME: &'static str = "QemuLedState";
}

impl Encoding for QemuLedState {
    const ID: EncodingId = EncodingId::QEMU_LED_STATE;
    const IS_PSEUDO: bool = true;
    const TAG_LENGTH: usize = 0;

    fn write_data(dst: &mut WriteCursor<'_>, data: &[u8]) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<Option<usize>, Error> {
        Self::find_frame_length(bytes)
    }
}

impl Encode for QemuLedState {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);
        dst.write_u8(self.bits());
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl FindLength for QemuLedState {
    const FIXED_PART_SIZE: usize = 1 /* state */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        if bytes.is_empty() {
            return Ok(None);
        }
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Decode<'_> for QemuLedState {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        Ok(Self::from_bits_retain(src.read_u8()))
    }
}

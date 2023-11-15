#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod auto_frame_update;
mod cursor;
mod display_info;
mod set_display;

use core::any::Any;

use ironvnc_pdu::client::ClientPdu;
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::encoding::{Encoding, EncodingId};
use ironvnc_pdu::pixel_format::PixelFormat;
use ironvnc_pdu::{
    cast_length, define_encoding_set, ensure_fixed_part_size, ensure_size, impl_pdu_pod, Error, Pdu, PduDecode,
    PduEncode, PduHint, TypedPdu,
};

#[rustfmt::skip]
pub use display_info::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2, DisplayInfoPduHint};
pub use auto_frame_update::ArdAutoFrameUpdate;
pub use cursor::{ArdCursorImageAlpha, ArdCursorPosition, CursorPduHint, OwnedArdCursorImageAlpha};
pub use set_display::ArdSetDisplay;

#[derive(Debug)]
pub enum ArdClientPduHint {
    ArdAutoFrameUpdate,
    ArdSetDisplay,
}

impl PduHint for ArdClientPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdClientPduHint::ArdAutoFrameUpdate => "ArdAutoFrameUpdate",
            ArdClientPduHint::ArdSetDisplay => "ArdSetDisplay",
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArdClientMessageHint;

impl PduHint for ArdClientMessageHint {
    fn as_str(&self) -> &'static str {
        "ArdClientMessageHint"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ArdClientMessage {
    ArdAutoFrameUpdate(ArdAutoFrameUpdate),
    ArdSetDisplay(ArdSetDisplay),
}

impl ClientPdu for ArdClientMessage {}

impl_pdu_pod!(ArdClientMessage);

impl Pdu for ArdClientMessage {
    const HINT: &'static dyn PduHint = &ArdClientMessageHint;
    const FIXED_PART_SIZE: usize = 1 /*  message-type */;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        match bytes[0] {
            ArdAutoFrameUpdate::MESSAGE_TYPE => ArdAutoFrameUpdate::find_frame_length(bytes),
            ArdSetDisplay::MESSAGE_TYPE => ArdSetDisplay::find_frame_length(bytes),
            unexpected => Err(Error::UnexpectedMessageType {
                name: Self::HINT.as_str(),
                got: unexpected,
            }),
        }
    }
}

impl PduEncode for ArdClientMessage {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(ard_auto_frame_update) => ard_auto_frame_update.encode_cursor(dst),
            ArdClientMessage::ArdSetDisplay(ard_set_display) => ard_set_display.encode_cursor(dst),
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(_) => &ArdClientPduHint::ArdAutoFrameUpdate,
            ArdClientMessage::ArdSetDisplay(_) => &ArdClientPduHint::ArdSetDisplay,
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(ard_auto_frame_update) => ard_auto_frame_update.frame_length(),
            ArdClientMessage::ArdSetDisplay(ard_set_display) => ard_set_display.frame_length(),
        }
    }
}

impl<'de> PduDecode<'de> for ArdClientMessage {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error>
    where
        Self: Sized,
    {
        ensure_fixed_part_size!(in: src);

        let message = match src.peek_u8() {
            ArdAutoFrameUpdate::MESSAGE_TYPE => {
                ArdClientMessage::ArdAutoFrameUpdate(ArdAutoFrameUpdate::decode_cursor(src)?)
            }
            ArdSetDisplay::MESSAGE_TYPE => ArdClientMessage::ArdSetDisplay(ArdSetDisplay::decode_cursor(src)?),
            unexpected => {
                return Err(Error::UnexpectedMessageType {
                    name: Self::HINT.as_str(),
                    got: unexpected,
                })
            }
        };

        Ok(message)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArdMvs;

impl Encoding for ArdMvs {
    const ID: EncodingId = EncodingId::ARD_MVS;

    const IS_PSEUDO: bool = false;

    const TAG_LENGTH: usize = 4;

    fn write_data(data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u32(cast_length!(data.len(), "ArdMvs", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn read_data<'de>(src: &mut ReadCursor<'de>, _: &PixelFormat, _: u16, _: u16) -> Result<&'de [u8], Error> {
        ensure_size!(name: "ArdMvs", in: src, size: Self::TAG_LENGTH);
        let len = cast_length!(src.read_u32(), "ArdMvs", "length")?;
        ensure_size!(name: "ArdMvs", in: src, size: len);
        Ok(src.read_slice(len))
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        ensure_size!(name: "ArdMvs", in: bytes, size: Self::TAG_LENGTH);

        // TODO(@CBenoit): use `split_array_ref` when stabilized (https://github.com/rust-lang/rust/issues/90091)
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        // The tag only contains the length of the payload
        let len: usize = cast_length!(u32::from_be_bytes(tag), "ArdMvs", "length")?;

        Ok(Self::TAG_LENGTH + len)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArdDisplayInfoId;

impl Encoding for ArdDisplayInfoId {
    const ID: EncodingId = EncodingId::ARD_DISPLAY_INFO_ID;

    const IS_PSEUDO: bool = true;

    const TAG_LENGTH: usize = 0;

    fn write_data(data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_slice(data);
        Ok(())
    }

    fn read_data<'de>(src: &mut ReadCursor<'de>, _: &PixelFormat, _: u16, _: u16) -> Result<&'de [u8], Error> {
        let len = ArdDisplayInfo::find_frame_length(src.remaining())?;
        ensure_size!(name: "ArdDisplayInfo", in: src, size: len);
        Ok(src.read_slice(len))
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        ArdDisplayInfo::find_frame_length(bytes)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ArdDisplayInfoId2;

impl Encoding for ArdDisplayInfoId2 {
    const ID: EncodingId = EncodingId::ARD_DISPLAY_INFO_ID_2;

    const IS_PSEUDO: bool = true;

    const TAG_LENGTH: usize = 2;

    fn write_data(data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        dst.write_u16(cast_length!(data.len(), "ArdDisplayInfoId2", "length")?);
        dst.write_slice(data);
        Ok(())
    }

    fn read_data<'de>(src: &mut ReadCursor<'de>, _: &PixelFormat, _: u16, _: u16) -> Result<&'de [u8], Error> {
        ensure_size!(name: "ArdDisplayInfoId2", in: src, size: Self::TAG_LENGTH);
        let len = usize::from(src.read_u16());
        ensure_size!(name: "ArdDisplayInfoId2", in: src, size: len);
        Ok(src.read_slice(len))
    }

    fn find_data_length(bytes: &[u8], _: &PixelFormat, _: u16, _: u16) -> Result<usize, Error> {
        ensure_size!(name: "ArdDisplayInfoId2", in: bytes, size: Self::TAG_LENGTH);

        // TODO(@CBenoit): use `split_array_ref` when stabilized (https://github.com/rust-lang/rust/issues/90091)
        let tag: [u8; Self::TAG_LENGTH] = bytes[..Self::TAG_LENGTH].try_into().unwrap();

        let len = usize::from(u16::from_be_bytes(tag));

        Ok(Self::TAG_LENGTH + len)
    }
}

define_encoding_set! {
    #[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
    pub enum ArdEncoding {
        ArdMvs,
        ArdDisplayInfoId,
        ArdDisplayInfoId2,
        ArdCursorImageAlpha,
        ArdCursorPosition,
    }
}

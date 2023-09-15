#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

mod auto_frame_update;
mod display_info;

use core::any::Any;
#[rustfmt::skip]
pub use display_info::{ArdDisplay, ArdDisplay2, ArdDisplayInfo, ArdDisplayInfo2};
pub use auto_frame_update::ArdAutoFrameUpdate;
use ironvnc_pdu::client::ClientPdu;
use ironvnc_pdu::cursor::{ReadCursor, WriteCursor};
use ironvnc_pdu::encoding::{Context, EncodingSet, EncodingType};
#[cfg(feature = "arbitrary")]
use ironvnc_pdu::encoding::{Encoding, EncodingSetArbitrary};
use ironvnc_pdu::{
    cast_length, ensure_fixed_part_size, ensure_size, impl_pdu_pod, Error, ErrorContext, Pdu, PduDecode, PduEncode,
    PduHint, TypedPdu,
};

#[derive(Debug)]
pub enum ArdClientPduHint {
    ArdAutoFrameUpdate,
}

impl PduHint for ArdClientPduHint {
    fn as_str(&self) -> &'static str {
        match &self {
            ArdClientPduHint::ArdAutoFrameUpdate => "ArdAutoFrameUpdate",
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
        }
    }

    fn hint(&self) -> &'static dyn PduHint {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(_) => &ArdClientPduHint::ArdAutoFrameUpdate,
        }
    }

    fn frame_length(&self) -> usize {
        match self {
            ArdClientMessage::ArdAutoFrameUpdate(ard_auto_frame_update) => ard_auto_frame_update.frame_length(),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum EncodingTypeArd {
    Image(ImageEncodingArd),
    Pseudo(PseudoEncodingArd),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ImageEncodingArd {
    Mvs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum PseudoEncodingArd {
    DisplayInfoId,
    DisplayInfoId2,
}

impl TryFrom<EncodingType> for EncodingTypeArd {
    type Error = Error;
    fn try_from(value: EncodingType) -> Result<Self, Self::Error> {
        match value {
            EncodingType::MVS => Ok(EncodingTypeArd::Image(ImageEncodingArd::Mvs)),
            EncodingType::DISPLAY_INFO_ID => Ok(EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId)),
            EncodingType::DISPLAY_INFO_ID2 => Ok(EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2)),
            _ => Err(Error::Other {
                context: ErrorContext::new("Encoding type is not supported by ARD"),
            }),
        }
    }
}

impl From<EncodingTypeArd> for EncodingType {
    fn from(value: EncodingTypeArd) -> EncodingType {
        match value {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => EncodingType::MVS,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => EncodingType::DISPLAY_INFO_ID,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => EncodingType::DISPLAY_INFO_ID2,
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct EncodingSetArd;

impl EncodingSet for EncodingSetArd {
    type Type = EncodingTypeArd;

    fn write_data(encoding_type: EncodingTypeArd, data: &[u8], dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        match encoding_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => {
                dst.write_u32(cast_length!(data.len(), "MVS-encoding", "length")?);
                dst.write_slice(data);
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => dst.write_slice(data),
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => {
                dst.write_u16(cast_length!(data.len(), "DisplayInfo2", "length")?);
                dst.write_slice(data);
            }
        }
        Ok(())
    }

    fn read_data<'r>(
        encoding_type: EncodingTypeArd,
        _context: &Context<'_>,
        src: &mut ReadCursor<'r>,
    ) -> Result<&'r [u8], Error> {
        match encoding_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => {
                ensure_size!(name: "MVS encoding data length", in: src, size: 4);
                let len = cast_length!(src.read_u32(), "MVS-encoding", "length")?;

                ensure_size!(name: "MVS encoding data", in: src, size: len);
                Ok(src.read_slice(len))
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => {
                ensure_size!(name: "DisplayInfo encoding data header", in: src, size: ArdDisplayInfo::FIXED_PART_SIZE);

                let len = ArdDisplayInfo::find_frame_length(src.peek_slice(ArdDisplayInfo::FIXED_PART_SIZE))?;
                ensure_size!(name: "DisplayInfo encoding data", in: src, size: len);
                Ok(src.read_slice(len))
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => {
                ensure_size!(name: "DisplayInfo2 encoding data length", in: src, size: 2);
                let len = usize::from(src.read_u16());

                ensure_size!(name: "DisplayInfo2 encoding data", in: src, size: len);
                Ok(src.read_slice(len))
            }
        }
    }

    fn find_data_length(
        encoding_type: EncodingTypeArd,
        _context: &Context<'_>,
        src: &mut ReadCursor<'_>,
    ) -> Result<usize, Error> {
        match encoding_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => {
                ensure_size!(name: "MVS encoding data length", in: src, size: 4);
                let len = cast_length!(src.read_u32(), "MVS-encoding", "length")?;

                ensure_size!(name: "MVS encoding data", in: src, size: len);
                let _ = src.read_slice(len);
                Ok(4 + len)
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => {
                ensure_size!(name: "DisplayInfo encoding data header", in: src, size: ArdDisplayInfo::FIXED_PART_SIZE);
                let len = ArdDisplayInfo::find_frame_length(src.peek_slice(ArdDisplayInfo::FIXED_PART_SIZE))?;

                ensure_size!(name: "DISPLAY_INFO_ID encoding data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(len)
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => {
                ensure_size!(name: "DisplayInfo2 encoding data length", in: src, size: 2);
                let len = usize::from(src.read_u16());
                ensure_size!(name: "DisplayInfo2 encoding data", in: src, size: len);
                let _ = src.read_slice(len);

                Ok(2 + len)
            }
        }
    }

    fn tag_length(encoding_type: Self::Type) -> usize {
        match encoding_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => 4,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => 0,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => 2,
        }
    }

    fn raw_encoding_type(encoding_type: Self::Type) -> EncodingType {
        match encoding_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => EncodingType::MVS,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => EncodingType::DISPLAY_INFO_ID,
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => EncodingType::DISPLAY_INFO_ID2,
        }
    }

    #[cfg(feature = "arbitrary")]
    fn arbitrary_encoding_type(u: &mut arbitrary::Unstructured) -> arbitrary::Result<Self::Type> {
        u.arbitrary()
    }
}

#[cfg(feature = "arbitrary")]
impl EncodingSetArbitrary for EncodingSetArd {
    type EncodingSet = EncodingSetArd;

    fn arbitrary_with_context<'a>(
        context: Context<'_>,
        u: &mut arbitrary::Unstructured<'a>,
    ) -> arbitrary::Result<Encoding<'a, Self::EncodingSet>> {
        use arbitrary::Arbitrary;
        use ironvnc_pdu::vec::VncSlice;

        let encoding_set_type = EncodingTypeArd::arbitrary(u)?;

        let encoding_data = match encoding_set_type {
            EncodingTypeArd::Image(ImageEncodingArd::Mvs) => {
                let size = u.choose_index(cast_length!(u32::MAX, "MVS-encoding", "length").unwrap())?;
                VncSlice::from_slice(u.bytes(size)?)
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId) => {
                let mut header = Vec::new();
                header.extend_from_slice(&context.width.to_be_bytes());
                header.extend_from_slice(&context.height.to_be_bytes());
                let version: u32 = cast_length!(
                    u.choose_index(cast_length!(u32::MAX, "DISPLAY_INFO_ID", "version").unwrap())?,
                    "DISPLAY_INFO_ID",
                    "version"
                )
                .unwrap();
                header.extend_from_slice(&version.to_be_bytes());

                let displays_count: u16 = cast_length!(
                    u.choose_index(usize::from(u16::MAX))?,
                    "DISPLAY_INFO_ID",
                    "displays count"
                )
                .unwrap();
                header.extend_from_slice(&displays_count.to_be_bytes());

                VncSlice::from_bytes(
                    [
                        header,
                        u.bytes(ArdDisplay::FIXED_PART_SIZE * usize::from(displays_count))?
                            .to_vec(),
                    ]
                    .concat(),
                )
            }
            EncodingTypeArd::Pseudo(PseudoEncodingArd::DisplayInfoId2) => {
                let size = u.choose_index(cast_length!(u16::MAX, "MVS-encoding", "length").unwrap())?;
                VncSlice::from_slice(u.bytes(size)?)
            }
        };

        Ok(Encoding {
            encoding_type: encoding_set_type.into(),
            encoding_data,
        })
    }
}

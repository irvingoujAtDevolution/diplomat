use alloc::format;
use core::fmt::{Debug, Formatter};

use bitreader::BitReader;
use ironvnc_pdu::cursor::ReadCursor;
use ironvnc_pdu::string::VncString;
use ironvnc_pdu::{cast_length, ensure_fixed_part_size, Error, ErrorContext, Pdu, PduDecode, PduHint};

use crate::check_bitreader;

const MVS_PRIMARY_HEADER_SIZE: usize = 5;
const MVS_PARTIAL_HEADER_SIZE: usize = 2;
pub const MVS_QUANTIZATION_SIZE: usize = 64;

#[derive(Debug)]
struct MvsUpdateTypePduHint;

impl PduHint for MvsUpdateTypePduHint {
    fn as_str(&self) -> &'static str {
        "MVS Update type"
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug)]
enum MvsPduHint {
    PrimaryHeader,
    PartialHeader,
    Quantization,
}

impl PduHint for MvsPduHint {
    fn as_str(&self) -> &'static str {
        match self {
            MvsPduHint::PrimaryHeader => "MVS Primary header",
            MvsPduHint::PartialHeader => "MVS Partial header",
            MvsPduHint::Quantization => "MVS Quantization",
        }
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }
}

#[derive(Debug)]
pub(crate) enum MvsUpdateType<'a> {
    Primary(MvsPrimaryHeader<'a>),
    Partial(MvsPartialHeader),
    Quantization(MvsQuantizationHeader<'a>),
}

impl Pdu for MvsUpdateType<'_> {
    const HINT: &'static dyn PduHint = &MvsUpdateTypePduHint;
    const FIXED_PART_SIZE: usize = 1;

    fn find_frame_length(bytes: &[u8]) -> Result<usize, Error> {
        ensure_fixed_part_size!(in: bytes);

        let update_type = UpdateType::try_from(bytes[0])?;

        match update_type {
            UpdateType::Primary => MvsPrimaryHeader::find_frame_length(bytes),
            UpdateType::Partial => MvsPartialHeader::find_frame_length(bytes),
            UpdateType::Quantization => MvsQuantizationHeader::find_frame_length(bytes),
        }
    }
}

impl<'de> PduDecode<'de> for MvsUpdateType<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let update_type = UpdateType::try_from(src.read_u8())?;

        Ok(match update_type {
            UpdateType::Primary => MvsUpdateType::Primary(MvsPrimaryHeader::decode_cursor(src)?),
            UpdateType::Partial => MvsUpdateType::Partial(MvsPartialHeader::decode_cursor(src)?),
            UpdateType::Quantization => MvsUpdateType::Quantization(MvsQuantizationHeader::decode_cursor(src)?),
        })
    }
}

pub(crate) struct MvsPrimaryHeader<'a> {
    pub(crate) quality_high: u8,
    pub(crate) quality_low: u8,
    pub(crate) reader: BitReader<'a>,
}

impl MvsPrimaryHeader<'_> {
    pub(crate) fn read_primary_tile_type(&mut self) -> Result<(PrimaryTileType, u32), Error> {
        let mut count = 0u32;

        let tp = PrimaryTileType::try_from(check_bitreader!(self.reader.read_u8(3)))?;

        if check_bitreader!(self.reader.read_bool()) {
            let val1 = check_bitreader!(self.reader.read_u32(4));
            if val1 == 15 {
                let val2 = check_bitreader!(self.reader.read_u32(8));
                if val2 & 0x80 != 0 {
                    let val3 = check_bitreader!(self.reader.read_u32(8));
                    if val3 & 0x80 != 0 {
                        let val4 = check_bitreader!(self.reader.read_u32(8));
                        count = ((val4 << 14) | ((val3 & 0x7F) << 7) | (val2 & 0x7F)) + 16;
                    } else {
                        count = ((val3 << 7) | (val2 & 0x7F)) + 16;
                    }
                } else {
                    count = val2 + 16;
                }
            } else {
                count = val1 + 1;
            }
        }

        Ok((tp, count))
    }
}

impl Pdu for MvsPrimaryHeader<'_> {
    const HINT: &'static dyn PduHint = &MvsPduHint::PrimaryHeader;
    const FIXED_PART_SIZE: usize = MVS_PRIMARY_HEADER_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for MvsPrimaryHeader<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let quality_high = src.read_u8();
        let quality_low = src.read_u8();
        let image_buffer_offset: usize = cast_length!(
            u32::from_be_bytes([0, src.read_u8(), src.read_u8(), src.read_u8()]),
            "MVS decode primary",
            "image buffer offset"
        )?;

        if image_buffer_offset <= src.pos() {
            return Err(Error::NotEnoughBytes {
                name: "MVS Primary header image buffer offset",
                received: image_buffer_offset,
                expected: src.pos(),
            });
        }

        if image_buffer_offset - src.pos() > src.len() {
            return Err(Error::InvalidMessage {
                name: "MVS Primary header image buffer offset",
                field: "image_buffer_offset",
                reason: "Points to past the end of available data",
            });
        }

        let mut reader = BitReader::new(src.read_slice(image_buffer_offset - src.pos()));
        check_bitreader!(reader.skip(1), "Failed to skip a bit of MVS Primary header reader");

        Ok(Self {
            quality_high,
            quality_low,
            reader,
        })
    }
}

impl<'a> Debug for MvsPrimaryHeader<'a> {
    fn fmt(&self, f: &mut Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MvsPrimaryHeader")
            .field("quality_high", &self.quality_high)
            .field("quality_low", &self.quality_low)
            .finish()
    }
}

#[derive(Debug, PartialEq)]
pub enum PrimaryTileType {
    White = 0,
    LastMatch = 1,
    UpperMatch = 2,
    BlackWhite = 3,
    TwoColor = 4,
    Dct = 5,
    IndexCached = 6,
    LastCached = 7,
}

impl TryFrom<u8> for PrimaryTileType {
    type Error = crate::Error;

    fn try_from(value: u8) -> Result<Self, Error> {
        match value {
            0 => Ok(PrimaryTileType::White),
            1 => Ok(PrimaryTileType::LastMatch),
            2 => Ok(PrimaryTileType::UpperMatch),
            3 => Ok(PrimaryTileType::BlackWhite),
            4 => Ok(PrimaryTileType::TwoColor),
            5 => Ok(PrimaryTileType::Dct),
            6 => Ok(PrimaryTileType::IndexCached),
            7 => Ok(PrimaryTileType::LastCached),
            _ => Err(Error::Other {
                context: ErrorContext::new("Failed to decode MVS primary tile type")
                    .with_reason(VncString::from(format!("Unknown MVS primary tile type: {value}"))),
            }),
        }
    }
}

impl From<PrimaryTileType> for u8 {
    fn from(value: PrimaryTileType) -> Self {
        value as u8
    }
}

#[derive(Debug)]
pub(crate) struct MvsPartialHeader {
    pub(crate) cr_count: u8,
    pub(crate) cb_count: u8,
}

impl Pdu for MvsPartialHeader {
    const HINT: &'static dyn PduHint = &MvsPduHint::PartialHeader;
    const FIXED_PART_SIZE: usize = MVS_PARTIAL_HEADER_SIZE;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl PduDecode<'_> for MvsPartialHeader {
    fn decode_cursor(src: &mut ReadCursor) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            cr_count: src.read_u8().min(64),
            cb_count: src.read_u8().min(64),
        })
    }
}

#[derive(Debug)]
pub enum PartialTileType {
    None = 0,
    Dct = 1,
    Match = 2,
    Cached = 3,
}

impl TryFrom<u8> for PartialTileType {
    type Error = crate::Error;

    fn try_from(value: u8) -> Result<Self, Error> {
        match value {
            0 => Ok(PartialTileType::None),
            1 => Ok(PartialTileType::Dct),
            2 => Ok(PartialTileType::Match),
            3 => Ok(PartialTileType::Cached),
            _ => Err(Error::Other {
                context: ErrorContext::new("Unknown MVS partial tile type")
                    .with_reason(VncString::from(format!("Unknown MVS partial tile type: {value}"))),
            }),
        }
    }
}

impl From<PartialTileType> for u8 {
    fn from(value: PartialTileType) -> Self {
        value as u8
    }
}

#[derive(Debug)]
pub(crate) struct MvsQuantizationHeader<'a> {
    pub(crate) luminance_quantization: &'a [u8],
    pub(crate) chrominance_quantization: &'a [u8],
}

impl Pdu for MvsQuantizationHeader<'_> {
    const HINT: &'static dyn PduHint = &MvsPduHint::Quantization;
    const FIXED_PART_SIZE: usize = MVS_QUANTIZATION_SIZE * 2;

    fn find_frame_length(_: &[u8]) -> Result<usize, Error> {
        Ok(Self::FIXED_PART_SIZE)
    }
}

impl<'de> PduDecode<'de> for MvsQuantizationHeader<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            luminance_quantization: src.read_slice(MVS_QUANTIZATION_SIZE),
            chrominance_quantization: src.read_slice(MVS_QUANTIZATION_SIZE),
        })
    }
}

#[derive(Debug)]
enum UpdateType {
    Primary = 0,
    Partial = 1,
    Quantization = 2,
}

impl TryFrom<u8> for UpdateType {
    type Error = Error;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(UpdateType::Primary),
            1 => Ok(UpdateType::Partial),
            2 => Ok(UpdateType::Quantization),
            _ => Err(Error::InvalidMessage {
                name: "MVS Update type",
                field: "update-type",
                reason: "invalid value",
            }),
        }
    }
}

impl From<UpdateType> for u8 {
    fn from(value: UpdateType) -> Self {
        value as u8
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    #[test]
    fn decode_partial_tile_type_white() {
        let data = vec![0x0F, 0xDD, 0x9D, 0x36, 0x80, 0x6D];
        let mut bits_reader = BitReader::new(&data);
        bits_reader.skip(1).unwrap();
        let mut header = MvsPrimaryHeader {
            quality_high: 0,
            quality_low: 0,
            reader: bits_reader,
        };

        let (tp, count) = header.read_primary_tile_type().unwrap();

        assert_eq!(PrimaryTileType::White, tp);
        assert_eq!(7499, count);
    }

    #[test]
    fn decode_partial_tile_type_two_color() {
        let data = vec![0x41, 0xFD, 0xD1, 0xD3, 0x68, 0x00, 0x60, 0x81, 0xB4];
        let mut bits_reader = BitReader::new(&data);
        bits_reader.skip(1).unwrap();

        let mut header = MvsPrimaryHeader {
            quality_high: 0,
            quality_low: 0,
            reader: bits_reader,
        };

        let (tp, count) = header.read_primary_tile_type().unwrap();

        assert_eq!(PrimaryTileType::TwoColor, tp);
        assert_eq!(0, count);
    }
}

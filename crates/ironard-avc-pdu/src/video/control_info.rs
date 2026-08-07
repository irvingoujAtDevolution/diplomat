use bitflags::bitflags;
use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, ReadCursor, StaticHint, StaticName as _, WriteCursor, cast_length,
    ensure_size, impl_pdu_pod,
};

#[derive(Debug, Clone, Copy)]
pub struct VcMediaControlInfoFaceTimeVideoHint;

impl Hint for VcMediaControlInfoFaceTimeVideoHint {
    fn as_str(&self) -> &'static str {
        "VcMediaControlInfoFaceTimeVideo"
    }
}

/// Maximum size of FEC (Forward Error Correction) data in bytes.
const MAX_FEC_DATA_SIZE: usize = 0x24;

bitflags! {
    /// Flags indicating which optional fields are present in the media control info.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct MediaControlFlags: u8 {
        /// Frame info (total_packets_per_frame + frame_sequence_number) is present.
        const HAS_FRAME_INFO = 1 << 0;
        /// LTR timestamp is present.
        const HAS_LTR_TIMESTAMP = 1 << 1;
        /// FEC data is present.
        const HAS_FEC_DATA = 1 << 2;
        /// Probe size is present (appended at the end of the extension data).
        const HAS_PROBE_SIZE = 1 << 3;

         const _ = !0;
    }
}

/// FaceTime video media control info, carried as an RTP header extension.
///
/// ## Wire format
///
/// The header is a 32-bit big-endian value with the following layout:
///
/// ```text
/// 0                   1                   2                   3
/// 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// |Ver|  CamStat  |  LTR  | Flags |    Payload Length (words)      |
/// +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
/// ```
///
/// - `Ver` (2 bits): Protocol version.
/// - `CamStat` (6 bits): Camera status.
/// - `LTR` (4 bits): Long-Term Reference picture bits.
/// - `Flags` (4 bits): Indicates presence of optional fields.
/// - `Payload Length` (16 bits): Length of the payload following the header, in 4-byte words.
///
/// The optional payload fields, in order:
///
/// 1. **LTR Timestamp** (4 bytes, LE u32) — present when `HAS_LTR_TIMESTAMP` flag is set.
/// 2. **Frame Info** (4 bytes: 2× BE u16) — present when version == 2 and `HAS_FRAME_INFO` flag is set.
///    Contains `total_packets_per_frame` and `frame_sequence_number`.
/// 3. **FEC Data** (variable, up to 36 bytes) — present when `HAS_FEC_DATA` flag is set.
///    Occupies the remaining space between the sequential fields and the trailing probe size.
/// 4. **Probe Size** (4 bytes, LE u32) — present when `HAS_PROBE_SIZE` flag is set.
///    Always located at the very end of the extension data.
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VcMediaControlInfoFaceTimeVideo {
    /// Protocol version (2 bits).
    pub version: u8,
    /// Camera status (6 bits).
    pub camera_status: u8,
    /// Long-Term Reference picture bits (4 bits).
    pub ltr_bits: u8,
    /// LTR timestamp. Present when the sender signals `HAS_LTR_TIMESTAMP`.
    pub ltr_timestamp: Option<u32>,
    /// Present when version == 2 and `HAS_FRAME_INFO` is set.
    pub frame_info: Option<FrameInfo>,
    /// Forward Error Correction data. Present when `HAS_FEC_DATA` is set. At most 36 bytes.
    pub fec_data: Option<FecData>,
    /// Probe size. Present when `HAS_PROBE_SIZE` is set. Located at the very end of the extension data.
    pub probe_size: Option<u32>,
}

#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameInfo {
    /// Total number of packets in the current frame.
    pub total_packets_per_frame: u16,
    /// Frame sequence number.
    pub frame_sequence_number: u16,
}

/// FEC (Forward Error Correction) data, up to 36 bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FecData {
    buf: [u8; MAX_FEC_DATA_SIZE],
    /// INVARIANT: `len` must always be <= `MAX_FEC_DATA_SIZE` and multiple of 4.
    len: u8,
}

#[cfg(feature = "arbitrary")]
impl arbitrary::Arbitrary<'_> for FecData {
    fn arbitrary(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Self> {
        let len = u.int_in_range(0..=MAX_FEC_DATA_SIZE / 4)? * 4;
        let mut buf = [0u8; MAX_FEC_DATA_SIZE];
        u.fill_buffer(&mut buf[..len])?;

        #[expect(
            clippy::as_conversions,
            reason = "FEC data length is guaranteed to be at most 36, which fits in a u8"
        )]
        let len = len as u8;
        Ok(Self { buf, len })
    }
}

impl FecData {
    /// Creates a new `FecData` instance from the given byte slice.
    ///
    /// Returns an error if the input data exceeds the maximum allowed size (36 bytes)
    /// or data len is not a multiple of 4 bytes.
    pub fn new(data: &[u8]) -> Result<Self, Error> {
        let Ok(len) = u8::try_from(data.len()) else {
            return Err(Error::InvalidMessage {
                name: "FecData",
                field: "data",
                reason: "FEC data length exceeds maximum representable value (255 bytes)",
            });
        };

        if usize::from(len) > MAX_FEC_DATA_SIZE {
            return Err(Error::InvalidMessage {
                name: "FecData",
                field: "data",
                reason: "FEC data length exceeds maximum allowed size of 36 bytes",
            });
        }

        if !data.len().is_multiple_of(4) {
            return Err(Error::InvalidMessage {
                name: "FecData",
                field: "data",
                reason: "FEC data length must be a multiple of 4 bytes",
            });
        }

        let mut buf = [0u8; MAX_FEC_DATA_SIZE];
        buf[..data.len()].copy_from_slice(data);

        Ok(Self { buf, len })
    }

    /// Returns the FEC data as a byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..usize::from(self.len)]
    }

    /// Returns the length of the FEC data in bytes.
    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// Returns true if the FEC data is empty.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl FindLength for VcMediaControlInfoFaceTimeVideo {
    const FIXED_PART_SIZE: usize = 4; // header

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        if bytes.len() < Self::FIXED_PART_SIZE {
            return Ok(None);
        }

        let mut src = ReadCursor::new(bytes);
        let header = src.read_u32();

        #[expect(
            clippy::as_conversions,
            reason = "using as cast deliberately to get the lower 16 bits of the header"
        )]
        let payload_content_length = usize::from(header as u16) * 4;
        Ok(Some(Self::FIXED_PART_SIZE + payload_content_length))
    }
}

impl Decode<'_> for VcMediaControlInfoFaceTimeVideo {
    fn decode_cursor(src: &mut ReadCursor<'_>) -> Result<Self, Error> {
        ensure_size!(in: src, size: Self::FIXED_PART_SIZE);

        let header = src.read_u32();
        #[expect(clippy::as_conversions, reason = "bit extraction from u32, result always fits in u8")]
        let (version, camera_status, ltr_bits, flags) = {
            (
                ((header >> 30) & 0x03) as u8,
                ((header >> 24) & 0x3F) as u8,
                ((header >> 20) & 0x0F) as u8,
                ((header >> 16) & 0xF) as u8,
            )
        };

        let flags = MediaControlFlags::from_bits_retain(flags);

        #[expect(
            clippy::as_conversions,
            reason = "using as cast deliberately to get the lower 16 bits of the header"
        )]
        let payload_content_length = usize::from(header as u16) * 4;
        ensure_size!(in: src, size: payload_content_length);

        let mut remaining = payload_content_length;

        // Parse LTR timestamp (4 bytes, LE u32).
        let ltr_timestamp = if flags.contains(MediaControlFlags::HAS_LTR_TIMESTAMP) {
            if remaining < 4 {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "payload content length",
                    reason: "LTR timestamp flag is set but payload content length is less than 4 bytes",
                });
            }

            remaining -= 4;
            Some(src.read_u32_le())
        } else {
            None
        };

        // Parse frame info (2× BE u16 = 4 bytes), only when version == 2.
        let frame_info = if version == 2 && flags.contains(MediaControlFlags::HAS_FRAME_INFO) {
            if remaining < 4 {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "payload content length",
                    reason: "frame info flag is set but payload content length is less than 4 bytes",
                });
            }

            let total_packets_per_frame = src.read_u16();
            let frame_sequence_number = src.read_u16();
            remaining -= 4;

            Some(FrameInfo {
                total_packets_per_frame,
                frame_sequence_number,
            })
        } else {
            if flags.contains(MediaControlFlags::HAS_FRAME_INFO) && version != 2 {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "frame info",
                    reason: "frame info flag is set but version is not 2",
                });
            }

            None
        };

        let probe_size_present = flags.contains(MediaControlFlags::HAS_PROBE_SIZE);

        // Parse FEC data (variable length, up to MAX_FEC_DATA_SIZE bytes)
        let fec_data = if flags.contains(MediaControlFlags::HAS_FEC_DATA) {
            let fec_len = if probe_size_present {
                remaining.checked_sub(4).ok_or(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "FEC data",
                    reason: "FEC data flag is set but remaining payload length is less than 4 bytes (not enough space for probe size which is also present)",
                })?
            } else {
                remaining
            };

            let fec_bytes = src.read_slice(fec_len);
            let fec_data = FecData::new(fec_bytes)?;

            remaining -= fec_len;
            Some(fec_data)
        } else {
            None
        };

        // Read probe size (located at the very end of the extension data).
        let probe_size = if probe_size_present {
            if remaining < 4 {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "payload content length",
                    reason: "probe size flag is set but remaining payload content length is less than 4 bytes",
                });
            }

            remaining -= 4;
            Some(src.read_u32_le())
        } else {
            None
        };

        if remaining != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "payload content length",
                reason: "unexpected trailing bytes in media control info",
            });
        }

        Ok(Self {
            version,
            camera_status,
            ltr_bits,
            ltr_timestamp,
            frame_info,
            fec_data,
            probe_size,
        })
    }
}

impl VcMediaControlInfoFaceTimeVideo {
    /// Validates the fields of the struct according to the protocol constraints.
    fn validate_self(&self) -> Result<(), Error> {
        if self.version & 0xFC != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "version",
                reason: "invalid version must be 2-bit value (0-3)",
            });
        }

        if self.camera_status & 0xC0 != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "camera_status",
                reason: "camera status must be a 6-bit value (0-63)",
            });
        }

        if self.ltr_bits & 0xF0 != 0 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "ltr_bits",
                reason: "LTR bits must be a 4-bit value (0-15)",
            });
        }

        if self.frame_info.is_some() && self.version != 2 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "frame_info",
                reason: "frame info can only be present when version is 2",
            });
        }

        if let Some(ref fec) = self.fec_data
            && (fec.len() > MAX_FEC_DATA_SIZE || !fec.len().is_multiple_of(4))
        {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "FEC data",
                reason: "FEC data must be a multiple of 4 bytes in length and less than or equal to 36 bytes",
            });
        }

        Ok(())
    }

    /// Computes the flags byte from the optional fields.
    fn flags(&self) -> MediaControlFlags {
        let mut flags = MediaControlFlags::empty();

        if self.ltr_timestamp.is_some() {
            flags |= MediaControlFlags::HAS_LTR_TIMESTAMP;
        }
        if self.frame_info.is_some() {
            flags |= MediaControlFlags::HAS_FRAME_INFO;
        }
        if self.fec_data.is_some() {
            flags |= MediaControlFlags::HAS_FEC_DATA;
        }
        if self.probe_size.is_some() {
            flags |= MediaControlFlags::HAS_PROBE_SIZE;
        }

        flags
    }

    /// Computes the payload content length in bytes (excluding the 4-byte header).
    fn payload_content_length(&self) -> usize {
        let mut len = 0usize;

        if self.ltr_timestamp.is_some() {
            len += 4;
        }
        if self.frame_info.is_some() {
            len += 4;
        }
        if let Some(ref fec) = self.fec_data {
            len += fec.len();
        }
        if self.probe_size.is_some() {
            len += 4;
        }

        len
    }
}

impl Encode for VcMediaControlInfoFaceTimeVideo {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        self.validate_self()?;

        ensure_size!(in: dst, size: self.frame_length());

        let flags = self.flags();
        let payload_content_length = self.payload_content_length();

        // The payload content length must be expressible in 4-byte word units
        // (i.e., the raw length divided by 4 must fit in a u16).
        let payload_content_length_words: u16 =
            cast_length!(payload_content_length / 4, "payload content length words")?;

        // Encode the 32-bit header
        let header: u32 = (u32::from(self.version & 0x3) << 30)
            | (u32::from(self.camera_status & 0x3F) << 24)
            | (u32::from(self.ltr_bits & 0xF) << 20)
            | (u32::from(flags.bits() & 0xF) << 16)
            | u32::from(payload_content_length_words);

        dst.write_u32(header);

        // Write LTR timestamp (LE u32)
        if let Some(ts) = self.ltr_timestamp {
            dst.write_u32_le(ts);
        }

        // Write frame info (2× BE u16)
        if let Some(frame_info) = &self.frame_info {
            dst.write_u16(frame_info.total_packets_per_frame);
            dst.write_u16(frame_info.frame_sequence_number);
        }

        // Write FEC data
        if let Some(ref fec) = self.fec_data {
            dst.write_slice(fec.as_bytes());
        }

        // Write probe size (LE u32) at the end
        if let Some(probe) = self.probe_size {
            dst.write_u32_le(probe);
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.payload_content_length()
    }
}

impl_pdu_pod!(VcMediaControlInfoFaceTimeVideo);

impl StaticHint for VcMediaControlInfoFaceTimeVideo {
    const HINT: &'static dyn Hint = &VcMediaControlInfoFaceTimeVideoHint;
}

use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, StaticName as _, VncSlice, WriteCursor,
    cast_length, check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing, impl_pdu_pod,
};

pub const ARD_SESSION_SELECT_INFO: u32 = 0x04;

#[derive(Debug)]
pub struct ArdSessionSelectInfoHint;

impl Hint for ArdSessionSelectInfoHint {
    fn as_str(&self) -> &'static str {
        "ArdSessionSelectInfo"
    }
}

/// The server capability record sent after `ArdServerInit` when
/// [`ARD_SESSION_SELECT_INFO`] is set.
#[derive(Debug, PartialEq)]
pub struct ArdSessionSelectInfo<'a> {
    pub data: VncSlice<'a>,
}

impl_pdu_borrowing!(ArdSessionSelectInfo, OwnedArdSessionSelectInfo);

impl StaticHint for ArdSessionSelectInfo<'_> {
    const HINT: &'static dyn Hint = &ArdSessionSelectInfoHint;
}

impl FindLength for ArdSessionSelectInfo<'_> {
    const FIXED_PART_SIZE: usize = 2;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let length = usize::from(u16::from_be_bytes([bytes[0], bytes[1]]));
        length
            .checked_add(Self::FIXED_PART_SIZE)
            .map(Some)
            .ok_or(Error::FieldTooBig {
                name: Self::NAME,
                field: "frame length",
            })
    }
}

impl<'a, 'de: 'a> Decode<'de> for ArdSessionSelectInfo<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let length = cast_length!(src.read_u16(), "session select info length")?;
        ensure_size!(in: src, size: length);
        Ok(Self {
            data: VncSlice::from_slice(src.read_slice(length)),
        })
    }
}

impl Encode for ArdSessionSelectInfo<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());
        dst.write_u16(cast_length!(self.data.len(), "session select info length")?);
        dst.write_slice(self.data.as_bytes());
        Ok(())
    }

    fn frame_length(&self) -> usize {
        self.data.len().saturating_add(Self::FIXED_PART_SIZE)
    }
}

impl IntoOwned for ArdSessionSelectInfo<'_> {
    type Owned = OwnedArdSessionSelectInfo;

    fn into_owned(self) -> Self::Owned {
        OwnedArdSessionSelectInfo {
            data: self.data.into_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArdSessionTarget {
    Console,
    VirtualDisplay,
}

impl ArdSessionTarget {
    pub const fn request_type(self) -> u8 {
        match self {
            Self::Console => 1,
            Self::VirtualDisplay => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdSessionSelect {
    pub target: ArdSessionTarget,
    pub computer_name: [u8; 64],
}

impl_pdu_pod!(ArdSessionSelect);

impl StaticHint for ArdSessionSelect {
    const HINT: &'static dyn Hint = &ArdSessionSelectHint;
}

#[derive(Debug)]
pub(crate) struct ArdSessionSelectHint;

impl Hint for ArdSessionSelectHint {
    fn as_str(&self) -> &'static str {
        "ArdSessionSelect"
    }
}

impl FindLength for ArdSessionSelect {
    // FreeVNC's packed structure is 74 bytes, although its `size` field is the legacy value 72.
    const FIXED_PART_SIZE: usize = 74;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdSessionSelect {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);
        dst.write_u16(72);
        dst.write_u16(1);
        dst.write_u32(0);
        dst.write_u8(self.target.request_type());
        dst.write_u8(0);
        dst.write_array(&self.computer_name);
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ArdSessionSelect {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let size = src.read_u16();
        let version = src.read_u16();
        let _reserved = src.read_u32();
        let target = match src.read_u8() {
            1 => ArdSessionTarget::Console,
            2 => ArdSessionTarget::VirtualDisplay,
            _ => {
                return Err(Error::InvalidMessage {
                    name: Self::NAME,
                    field: "request type",
                    reason: "expected console or virtual display",
                });
            }
        };
        let _reserved = src.read_u8();
        let computer_name = src.read_array();
        if size != 72 || version != 1 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "size or version",
                reason: "expected size 72 and version 1",
            });
        }
        Ok(Self { target, computer_name })
    }
}

#[derive(Debug)]
pub struct ArdSessionSelectResponseHint;

impl Hint for ArdSessionSelectResponseHint {
    fn as_str(&self) -> &'static str {
        "ArdSessionSelectResponse"
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArdSessionSelectResponse {
    pub status: u16,
    pub data: [u8; 74],
}

impl_pdu_pod!(ArdSessionSelectResponse);

impl ArdSessionSelectResponse {
    pub const FAILURE_STATUS: u16 = 4;
}

impl StaticHint for ArdSessionSelectResponse {
    const HINT: &'static dyn Hint = &ArdSessionSelectResponseHint;
}

impl FindLength for ArdSessionSelectResponse {
    // FreeVNC's packed structure is 82 bytes, although its `size` field is the legacy value 80.
    const FIXED_PART_SIZE: usize = 82;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for ArdSessionSelectResponse {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_fixed_part_size!(in: dst);
        dst.write_u16(80);
        dst.write_u16(1);
        dst.write_u16(0);
        dst.write_u16(self.status);
        dst.write_array(&self.data);
        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for ArdSessionSelectResponse {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let size = src.read_u16();
        let version = src.read_u16();
        let _reserved = src.read_u16();
        let status = src.read_u16();
        let data = src.read_array();
        if size != 80 || version != 1 {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "size or version",
                reason: "expected size 80 and version 1",
            });
        }
        Ok(Self { status, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_select_request_has_expected_wire_layout() {
        let mut computer_name = [0; 64];
        computer_name[..4].copy_from_slice(b"test");
        let request = ArdSessionSelect {
            target: ArdSessionTarget::VirtualDisplay,
            computer_name,
        };

        let encoded = request.encode_vec().expect("request must encode");
        assert_eq!(encoded.len(), 74);
        assert_eq!(&encoded[..8], &[0, 72, 0, 1, 0, 0, 0, 0]);
        assert_eq!(encoded[8], 2);
        assert_eq!(&encoded[10..14], b"test");
        assert_eq!(
            ArdSessionSelect::decode(&encoded).expect("request must decode"),
            request
        );
    }

    #[test]
    fn session_select_response_has_expected_wire_layout() {
        let response = ArdSessionSelectResponse {
            status: ArdSessionSelectResponse::FAILURE_STATUS,
            data: [0x5a; 74],
        };

        let encoded = response.encode_vec().expect("response must encode");
        assert_eq!(encoded.len(), 82);
        assert_eq!(&encoded[..8], &[0, 80, 0, 1, 0, 0, 0, 4]);
        assert_eq!(
            ArdSessionSelectResponse::decode(&encoded).expect("response must decode"),
            response
        );
    }

    #[test]
    fn session_select_info_is_length_prefixed() {
        let info = ArdSessionSelectInfo {
            data: VncSlice::from_slice(&[1, 2, 3]),
        };
        assert_eq!(info.encode_vec().expect("info must encode"), [0, 3, 1, 2, 3]);
        assert_eq!(
            ArdSessionSelectInfo::find_frame_length(&[0, 3]).expect("length must decode"),
            Some(5)
        );
    }
}

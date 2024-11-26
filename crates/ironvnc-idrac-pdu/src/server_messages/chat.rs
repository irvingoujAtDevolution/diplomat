use ironvnc_core::{
    check_fixed_part_size, ensure_fixed_part_size, ensure_size, Decode, Encode, Error, FindLength, IntoOwned,
    ReadCursor, StaticName, VncSlice, WriteCursor,
};

use crate::USER_NAME_LENGTH;

const UTF16_CODE_POINT_SIZE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat<'a> {
    pub client_id: u32,
    pub client_name: [u8; USER_NAME_LENGTH],
    pub message: VncSlice<'a>,
}

impl FindLength for Chat<'_> {
    const FIXED_PART_SIZE: usize = 4 /* client id */ + USER_NAME_LENGTH;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        src.advance(Self::FIXED_PART_SIZE);

        let remaining_bytes = src.len();

        for i in (0..remaining_bytes).step_by(UTF16_CODE_POINT_SIZE) {
            // Check if UTF-16 character is null-terminator.
            if src.read_u16() == 0 {
                return Ok(Some(Self::FIXED_PART_SIZE + i + UTF16_CODE_POINT_SIZE));
            }
        }

        Ok(None)
    }
}

impl Encode for Chat<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32(self.client_id);
        dst.write_array(&self.client_name);
        dst.write_slice(&self.message);
        // Write UTF-16 null-terminator.
        dst.write_array(&[0; UTF16_CODE_POINT_SIZE]);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.message.len() + UTF16_CODE_POINT_SIZE /* UTF-16 null-terminator */
    }
}

impl<'a, 'de: 'a> Decode<'de> for Chat<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let client_id = src.read_u32();
        let client_name = src.read_array();

        let remaining_bytes = src.len();
        let mut message = Vec::new();
        let mut found_null = false;

        for _ in (0..remaining_bytes).step_by(UTF16_CODE_POINT_SIZE) {
            let code_point = [src.read_u8(), src.read_u8()];
            // Check if UTF-16 character is null-terminator.
            if code_point == [0, 0] {
                found_null = true;
                break;
            }

            message.extend(code_point);
        }

        if !found_null {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "message",
                reason: "message does not contain a NULL-terminator",
            });
        }

        Ok(Chat {
            client_id,
            client_name,
            message: VncSlice::from(message),
        })
    }
}

impl IntoOwned for Chat<'_> {
    type Owned = Chat<'static>;

    fn into_owned(self) -> Self::Owned {
        Chat {
            message: self.message.into_owned(),
            ..self
        }
    }
}

impl StaticName for Chat<'_> {
    const NAME: &'static str = "ServerMessageChat";
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Chat<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let mut message: Vec<u8> = u.arbitrary()?;
        message.retain(|&b| b != 0);
        // Since this data represents the UTF-16 encoded string, we must ensure that its length is divisible by 2.
        message.extend_from_within(..);

        Ok(Chat {
            client_id: u.arbitrary()?,
            client_name: u.arbitrary()?,
            message: VncSlice::from(message),
        })
    }
}

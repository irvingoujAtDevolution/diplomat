use ironvnc_core::{
    check_fixed_part_size, ensure_fixed_part_size, ensure_size, Decode, Encode, Error, FindLength, IntoOwned,
    ReadCursor, StaticName, VncSlice, WriteCursor,
};

use crate::server_messages::{IDracString, UserName};
use crate::USER_NAME_LENGTH;

const UTF16_CODE_POINT_SIZE: usize = 2;
const UTF16_NULL_TERMINATOR: [u8; UTF16_CODE_POINT_SIZE] = [0; UTF16_CODE_POINT_SIZE];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat<'a> {
    pub client_id: u32,
    pub client_name: UserName,
    pub message: VncSlice<'a>,
}

impl Chat<'_> {
    pub fn message_codepoints(&self) -> impl Iterator<Item = u16> + '_ {
        self.message
            .chunks_exact(UTF16_CODE_POINT_SIZE)
            .map(|codepoint| u16::from_le_bytes([codepoint[0], codepoint[1]]))
    }
}

impl FindLength for Chat<'_> {
    const FIXED_PART_SIZE: usize = 4 /* client id */ + USER_NAME_LENGTH;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        src.advance(Self::FIXED_PART_SIZE);

        let null_terminator_idx = src
            .remaining()
            .chunks_exact(UTF16_CODE_POINT_SIZE)
            .position(|codepoint| codepoint == UTF16_NULL_TERMINATOR);

        if let Some(null_terminator_idx) = null_terminator_idx {
            Ok(Some(
                Self::FIXED_PART_SIZE + null_terminator_idx * UTF16_CODE_POINT_SIZE + UTF16_CODE_POINT_SIZE,
            ))
        } else {
            Ok(None)
        }
    }
}

impl Encode for Chat<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32_le(self.client_id);
        dst.write_array(&self.client_name.0);
        dst.write_slice(&self.message);
        dst.write_array(&UTF16_NULL_TERMINATOR);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.message.len() + UTF16_CODE_POINT_SIZE /* UTF-16 null-terminator */
    }
}

impl<'a, 'de: 'a> Decode<'de> for Chat<'a> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let client_id = src.read_u32_le();
        let client_name = src.read_array();

        let null_terminator_idx = src
            .remaining()
            .chunks_exact(UTF16_CODE_POINT_SIZE)
            .position(|codepoint| codepoint == UTF16_NULL_TERMINATOR);

        let Some(null_terminator_idx) = null_terminator_idx else {
            return Err(Error::InvalidMessage {
                name: Self::NAME,
                field: "message",
                reason: "message does not contain a NULL-terminator",
            });
        };

        let message = src.read_slice(null_terminator_idx * UTF16_CODE_POINT_SIZE);
        // Skip the NULL-terminator.
        src.advance(UTF16_CODE_POINT_SIZE);

        Ok(Chat {
            client_id,
            client_name: IDracString(client_name),
            message: VncSlice::from_slice(message),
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

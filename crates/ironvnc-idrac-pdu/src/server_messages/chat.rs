use ironvnc_core::{
    ensure_fixed_part_size, ensure_size, Decode, Encode, Error, FindLength, ReadCursor, StaticName, WriteCursor,
};

use crate::server_messages::{ChatMessage, IDracString, UserName};
use crate::{CHAT_MESSAGE_LENGTH, USER_NAME_LENGTH};

const UTF16_CODE_POINT_SIZE: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Chat {
    pub client_id: u32,
    pub client_name: UserName,
    pub message: ChatMessage,
}

impl Chat {
    pub fn parse_message(&self) -> impl Iterator<Item = char> + '_ {
        char::decode_utf16(
            self.message
                .0
                .chunks_exact(UTF16_CODE_POINT_SIZE)
                .map(|codepoint| u16::from_le_bytes([codepoint[0], codepoint[1]])),
        )
        .map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER))
        // We need to take only the useful information out of the `Chat` message, which ends with the null-terminator.
        // `char::MIN` it is the null-terminator.
        .take_while(|&c| c != char::MIN)
    }
}

impl FindLength for Chat {
    const FIXED_PART_SIZE: usize = 4 /* client id */ + USER_NAME_LENGTH + CHAT_MESSAGE_LENGTH;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl Encode for Chat {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u32_le(self.client_id);
        dst.write_array(&self.client_name.0);
        dst.write_slice(&self.message.0);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl<'de> Decode<'de> for Chat {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        let client_id = src.read_u32_le();
        let client_name = src.read_array();
        let message = src.read_array();

        Ok(Chat {
            client_id,
            client_name: IDracString(client_name),
            message: IDracString(message),
        })
    }
}

impl StaticName for Chat {
    const NAME: &'static str = "ServerMessageChat";
}

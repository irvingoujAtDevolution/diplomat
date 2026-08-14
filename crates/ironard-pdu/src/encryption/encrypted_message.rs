use ironvnc_core::{
    Decode, Encode, Error, FindLength, Hint, IntoOwned, ReadCursor, StaticHint, VncSlice, WriteCursor, cast_length,
    check_fixed_part_size, ensure_fixed_part_size, ensure_size, impl_pdu_borrowing,
};

use crate::encryption::ArdEncryptionHint;

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdEncryptedMessage<'a> {
    pub encrypted_message: VncSlice<'a>,
}

impl StaticHint for ArdEncryptedMessage<'_> {
    const HINT: &'static dyn Hint = &ArdEncryptionHint::ArdEncryptedMessage;
}

impl FindLength for ArdEncryptedMessage<'_> {
    const FIXED_PART_SIZE: usize = 2 /* encrypted size */;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);
        let encrypted_message_len = usize::from(src.read_u16());
        Ok(Some(Self::FIXED_PART_SIZE + encrypted_message_len))
    }
}

impl<'de> Decode<'de> for ArdEncryptedMessage<'de> {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let encrypted_message_len = usize::from(src.read_u16());
        ensure_size!(in: src, size: encrypted_message_len);

        Ok(Self {
            encrypted_message: src.read_slice(encrypted_message_len).into(),
        })
    }
}

impl Encode for ArdEncryptedMessage<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(cast_length!(self.encrypted_message.len(), "encrypted message length")?);
        dst.write_slice(&self.encrypted_message);

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.encrypted_message.len()
    }
}

impl_pdu_borrowing!(ArdEncryptedMessage, OwnedArdEncryptedMessage);

impl IntoOwned for ArdEncryptedMessage<'_> {
    type Owned = OwnedArdEncryptedMessage;

    fn into_owned(self) -> Self::Owned {
        OwnedArdEncryptedMessage {
            encrypted_message: self.encrypted_message.into_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdEncryptedMessageBody<'a> {
    pub data: VncSlice<'a>,
}

impl StaticHint for ArdEncryptedMessageBody<'_> {
    const HINT: &'static dyn Hint = &ArdEncryptionHint::ArdEncryptedMessageBody;
}

impl FindLength for ArdEncryptedMessageBody<'_> {
    const FIXED_PART_SIZE: usize = 2 /* data length */ ;

    fn find_frame_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_fixed_part_size!(in: bytes);
        let mut cursor = ReadCursor::new(bytes);
        let data_length = usize::from(cursor.read_u16());
        let padding_size = calculate_padding(data_length);

        Ok(Some(Self::FIXED_PART_SIZE + data_length + padding_size))
    }
}

impl<'a> Decode<'a> for ArdEncryptedMessageBody<'a> {
    fn decode_cursor(src: &mut ReadCursor<'a>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);
        let data_length = usize::from(src.read_u16());

        ensure_size!(in: src, size: data_length);
        let data = VncSlice::from(src.read_slice(data_length));

        let padding_size = calculate_padding(data_length);
        ensure_size!(in: src, size: padding_size);
        let _padding = src.read_slice(padding_size);

        Ok(Self { data })
    }
}

impl Encode for ArdEncryptedMessageBody<'_> {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());
        let data_length = cast_length!(self.data.len(), "data length")?;
        dst.write_u16(data_length);

        dst.write_slice(self.data.as_bytes());
        let padding_size = calculate_padding(self.data.len());
        for _ in 0..padding_size {
            dst.write_u8(0);
        }

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE + self.data.len() + calculate_padding(self.data.len())
    }
}

impl_pdu_borrowing!(ArdEncryptedMessageBody, OwnedArdEncryptedMessageBody);

impl IntoOwned for ArdEncryptedMessageBody<'_> {
    type Owned = OwnedArdEncryptedMessageBody;

    fn into_owned(self) -> Self::Owned {
        OwnedArdEncryptedMessageBody {
            data: self.data.into_owned(),
        }
    }
}

/// Computes the number of zero-padding bytes needed so that the total AES-128-CBC
/// frame (`OUTER_HEADER_SIZE + data_len + padding`) is a multiple of 16 bytes.
///
/// The outer header consists of: 1 (message type) + 1 (padding) + 2 (sequence)
/// + 2 (body length) + 2 (data length prefix of this sub-PDU) + ... totalling 22 bytes.
fn calculate_padding(data_len: usize) -> usize {
    // Outer ARD message envelope overhead is 22 bytes; total must align to 16.
    const OUTER_HEADER_SIZE: usize = 22;
    (16 - ((OUTER_HEADER_SIZE + data_len) % 16)) % 16
}

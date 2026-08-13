use ironvnc_core::{
    Decode, Encode, Encoding, EncodingId, Error, ErrorContext, FindLength, Hint, PixelFormat, ReadCursor, Secret,
    StaticHint, WriteCursor, ensure_fixed_part_size, ensure_size, impl_pdu_pod,
};

use crate::encryption::ArdEncryptionHint;

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ArdServerEncryptionCommand {
    EnableServerMessagesEncryption = 0,
}

impl TryFrom<u16> for ArdServerEncryptionCommand {
    type Error = Error;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(ArdServerEncryptionCommand::EnableServerMessagesEncryption),
            value => Err(Error::Other {
                context: ErrorContext::new("failed to convert u16 to ArdServerEncryptionCommand")
                    .with_reason(format!("unexpected command: only 0 is allowed, got {value}")),
            }),
        }
    }
}

impl From<ArdServerEncryptionCommand> for u16 {
    fn from(command: ArdServerEncryptionCommand) -> Self {
        match command {
            ArdServerEncryptionCommand::EnableServerMessagesEncryption => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdServerEncryption {
    pub command: ArdServerEncryptionCommand,
    pub version: u16,
    pub key: Secret<[u8; 16]>,
    pub iv: Secret<[u8; 16]>,
}

impl_pdu_pod!(ArdServerEncryption);

impl StaticHint for ArdServerEncryption {
    const HINT: &'static dyn Hint = &ArdEncryptionHint::ArdServerEncryption;
}

impl FindLength for ArdServerEncryption {
    const FIXED_PART_SIZE: usize = 2 /* command */ + 2 /* version */ + 16 /* key */ + 16 /* iv */;

    fn find_frame_length(_: &[u8]) -> Result<Option<usize>, Error> {
        Ok(Some(Self::FIXED_PART_SIZE))
    }
}

impl<'de> Decode<'de> for ArdServerEncryption {
    fn decode_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_fixed_part_size!(in: src);

        Ok(Self {
            command: src.read_u16().try_into()?,
            version: src.read_u16(),
            key: Secret::new(src.read_array()),
            iv: Secret::new(src.read_array()),
        })
    }
}

impl Encode for ArdServerEncryption {
    fn encode_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.frame_length());

        dst.write_u16(u16::from(self.command));
        dst.write_u16(self.version);
        dst.write_array(self.key.as_ref());
        dst.write_array(self.iv.as_ref());

        Ok(())
    }

    fn frame_length(&self) -> usize {
        Self::FIXED_PART_SIZE
    }
}

impl Encoding for ArdServerEncryption {
    const ID: EncodingId = EncodingId::ARD_SERVER_ENCRYPTION;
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

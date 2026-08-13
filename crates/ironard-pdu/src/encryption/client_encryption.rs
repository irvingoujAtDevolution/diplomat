use ironvnc_core::{
    BodyFindLength, DecodeBody, EncodeBody, Error, ErrorContext, Hint, Padding, ReadCursor, StaticHint, TypeTag,
    WriteCursor, cast_length, check_body_fixed_part_size, ensure_body_fixed_part_size, ensure_size, impl_pdu_pod,
};

use crate::encryption::ArdEncryptionHint;

#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum ArdClientEncryptionCommand {
    EnableServerMessagesEncryption = 1,
    EnableClientMessagesEncryption = 2,
}

impl TryFrom<u16> for ArdClientEncryptionCommand {
    type Error = Error;

    fn try_from(value: u16) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(ArdClientEncryptionCommand::EnableServerMessagesEncryption),
            2 => Ok(ArdClientEncryptionCommand::EnableClientMessagesEncryption),
            value => Err(Error::Other {
                context: ErrorContext::new("failed to convert u16 to ArdClientEncryptionCommand")
                    .with_reason(format!("unexpected command: only 1 or 2 is allowed, got {value}")),
            }),
        }
    }
}

impl From<ArdClientEncryptionCommand> for u16 {
    fn from(command: ArdClientEncryptionCommand) -> Self {
        match command {
            ArdClientEncryptionCommand::EnableServerMessagesEncryption => 1,
            ArdClientEncryptionCommand::EnableClientMessagesEncryption => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ArdClientEncryption {
    pub command: ArdClientEncryptionCommand,
    pub level: u16,
    pub methods: Vec<u32>,
}

impl ArdClientEncryption {
    pub fn enable_server_messages_encryption() -> Self {
        Self {
            command: ArdClientEncryptionCommand::EnableServerMessagesEncryption,
            level: 1,
            methods: vec![1],
        }
    }

    pub fn enable_client_messages_encryption() -> Self {
        Self {
            command: ArdClientEncryptionCommand::EnableClientMessagesEncryption,
            level: 1,
            methods: Vec::new(),
        }
    }
}

impl_pdu_pod!(ArdClientEncryption);

impl StaticHint for ArdClientEncryption {
    const HINT: &'static dyn Hint = &ArdEncryptionHint::ArdClientEncryption;
}

impl TypeTag for ArdClientEncryption {
    const MESSAGE_TYPE: u8 = 18;
}

impl BodyFindLength for ArdClientEncryption {
    const BODY_FIXED_PART_SIZE: usize = 1 /* padding */ + 2 /* command */ + 2 /* level */ + 2 /* number of methods */;

    fn find_body_length(bytes: &[u8]) -> Result<Option<usize>, Error> {
        check_body_fixed_part_size!(in: bytes);

        let mut src = ReadCursor::new(bytes);

        Padding::<1>::read(&mut src);

        let _command = src.read_u16();
        let _level = src.read_u16();
        let num_of_methods = usize::from(src.read_u16());

        Ok(Some(Self::BODY_FIXED_PART_SIZE + num_of_methods * size_of::<u32>()))
    }
}

impl<'de> DecodeBody<'de> for ArdClientEncryption {
    fn decode_body_cursor(src: &mut ReadCursor<'de>) -> Result<Self, Error> {
        ensure_body_fixed_part_size!(in: src);

        Padding::<1>::read(src);

        Ok(Self {
            command: src.read_u16().try_into()?,
            level: src.read_u16(),
            methods: {
                let len = usize::from(src.read_u16());
                ensure_size!(in: src, size: len * size_of::<u32>());

                core::iter::repeat_with(|| src.read_u32()).take(len).collect()
            },
        })
    }
}

impl EncodeBody for ArdClientEncryption {
    fn encode_body_cursor(&self, dst: &mut WriteCursor<'_>) -> Result<(), Error> {
        ensure_size!(in: dst, size: self.body_length());

        Padding::<1>::write(dst);

        dst.write_u16(u16::from(self.command));
        dst.write_u16(self.level);
        dst.write_u16(cast_length!(self.methods.len(), "number of methods")?);

        for m in &self.methods {
            dst.write_u32(*m);
        }

        Ok(())
    }

    fn body_length(&self) -> usize {
        Self::BODY_FIXED_PART_SIZE + self.methods.len() * size_of::<u32>()
    }
}

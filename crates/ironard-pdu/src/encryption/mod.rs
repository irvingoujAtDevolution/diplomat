use ironvnc_core::Hint;

pub(crate) mod client_encryption;
pub(crate) mod encrypted_message;
pub(crate) mod server_encryption;

#[derive(Debug, Clone, Copy)]
pub enum ArdEncryptionHint {
    ArdClientEncryption,
    ArdServerEncryption,
    ArdEncryptedMessage,
    ArdEncryptedMessageBody,
}

impl Hint for ArdEncryptionHint {
    fn as_str(&self) -> &'static str {
        match self {
            Self::ArdClientEncryption => "ArdClientEncryption",
            Self::ArdServerEncryption => "ArdServerEncryption",
            Self::ArdEncryptedMessage => "ArdEncryptedMessage",
            Self::ArdEncryptedMessageBody => "ArdEncryptedMessageBody",
        }
    }
}

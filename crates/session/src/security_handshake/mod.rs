mod ask_to_control;
mod ask_to_observe;
mod diffie_hellman;
mod none;
mod rsa_aes_ne;
mod vnc_authentication;

use alloc::boxed::Box;

#[rustfmt::skip]
pub use ask_to_control::{AskToControlAuthIdentity, AskToControlSecurityHandshake, AskToControlState};
pub use ask_to_observe::{AskToObserveAuthIdentity, AskToObserveSecurityHandshake, AskToObserveState};
pub use diffie_hellman::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake};
use ironvnc_pdu::handshake::SecurityType;
pub use none::NoSecurityHandshake;
pub use rsa_aes_ne::{RsaAesNeAuthIdentity, RsaAesNeSecurityHandshake};
pub use vnc_authentication::{VncAuthenticationAuthIdentity, VncAuthenticationHandshake, VncAuthenticationState};

use crate::decryptor::Decryptor;
use crate::encryptor::Encryptor;
use crate::{Error, Sequence};

// Convenience trait: `CryptoRngCore + Send + Sync`
pub trait VncRand: rand_core::CryptoRngCore + Send + Sync {}

impl<T: rand_core::CryptoRngCore + Send + Sync> VncRand for T {}

pub trait SecurityHandshake: Sequence + core::fmt::Debug {
    fn security_type(&self) -> SecurityType;
    fn encryptor(&self) -> Result<Box<dyn Encryptor>, Error>;
    fn decryptor(&self) -> Result<Box<dyn Decryptor>, Error>;
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Box<dyn SecurityHandshake> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(1)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            _ => unreachable!(),
        }
    }
}

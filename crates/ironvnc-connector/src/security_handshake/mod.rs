mod ask_to_control;
mod ask_to_observe;
mod diffie_hellman;
mod mslogon;
mod none;
mod rsa_aes;
mod rsa_aes_ne;
mod ultra;
mod vencrypt;
mod vnc_authentication;

#[rustfmt::skip]
pub use ask_to_control::{AskToControlAuthIdentity, AskToControlSecurityHandshake, AskToControlState};
pub use ask_to_observe::{AskToObserveAuthIdentity, AskToObserveSecurityHandshake, AskToObserveState};
pub use diffie_hellman::{DhAuthIdentity, DhAuthenticationState, DhSecurityHandshake};
use ironvnc_core::Secret;
pub use mslogon::{MsLogon2AuthIdentity, MsLogon2SecurityHandshake};
pub use none::NoSecurityHandshake;
pub use rsa_aes::RsaAesSecurityHandshake;
pub use rsa_aes_ne::{Ra2Context, RsaAesNeAuthIdentity, RsaAesNeSecurityHandshake};
pub use ultra::UltraSecurityHandshake;
pub use vencrypt::{VeNCryptAuthIdentity, VeNCryptSecurityHandshake};
pub use vnc_authentication::{VncAuthenticationAuthIdentity, VncAuthenticationHandshake, VncAuthenticationState};

use crate::security_handshake::diffie_hellman::AES128_KEY_LEN;
use crate::Sequence;

// Convenience trait: `CryptoRngCore + Send + Sync`
pub trait VncRand: rand_core::CryptoRngCore + Send + Sync {}

impl<T: rand_core::CryptoRngCore + Send + Sync> VncRand for T {}

#[derive(Debug, Clone, PartialEq)]
pub enum TransportUpgradeType {
    TLS,
    RA2(Option<Ra2Context>),
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum AuthenticatedData {
    ArdSessionKey(Secret<[u8; AES128_KEY_LEN]>),
}

// TODO(@CBenoit): move to ironvnc-core
pub trait SecurityHandshake<T>: Sequence + core::fmt::Debug {
    fn security_type(&self) -> T;
    fn transport_upgrade_type(&mut self) -> Option<TransportUpgradeType> {
        None
    }

    fn mark_transport_as_upgraded(&mut self) {}

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        None
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for Box<dyn SecurityHandshake<ironvnc_core::SecurityType>> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(10)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            1 => Ok(Box::new(UltraSecurityHandshake::arbitrary(u)?)),
            2 => Ok(Box::new(VncAuthenticationHandshake::arbitrary(u)?)),
            3 => Ok(Box::new(DhSecurityHandshake::arbitrary(u)?)),
            4 => Ok(Box::new(AskToControlSecurityHandshake::arbitrary(u)?)),
            5 => Ok(Box::new(AskToObserveSecurityHandshake::arbitrary(u)?)),
            6 => Ok(Box::new(RsaAesNeSecurityHandshake::arbitrary(u)?)),
            7 => Ok(Box::new(RsaAesSecurityHandshake::arbitrary(u)?)),
            8 => Ok(Box::new(MsLogon2SecurityHandshake::arbitrary(u)?)),
            9 => Ok(Box::new(VeNCryptSecurityHandshake::arbitrary(u)?)),
            _ => unreachable!(),
        }
    }
}

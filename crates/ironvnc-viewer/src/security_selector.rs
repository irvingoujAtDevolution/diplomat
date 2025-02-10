use ironvnc::ard_impl::{AskToControlSecurityHandshake, AskToObserveSecurityHandshake};
use ironvnc::connector::{GenericAuthIdentity, SecurityHandshake, SecuritySelector};
use ironvnc::core::SecurityType;
use ironvnc::realvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
use ironvnc::rfbext_impl::DhSecurityHandshake;
use ironvnc::rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};
use ironvnc::rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc::tightvnc_impl::TightSecurityHandshake;
use ironvnc::ultravnc_impl::{MsLogon2SecurityHandshake, UltraSecurityHandshake};
use ironvnc::vencrypt_impl::VeNCryptSecurityHandshake;
use tracing::debug;

#[derive(Copy, Clone, Debug)]
pub struct IronSecuritySelector;

impl SecuritySelector for IronSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
        debug!(?types, ?version, ?auth_identity, "Selecting security type");
        let best_weight = types.iter().filter_map(SecurityTypeWeight::from).max()?;

        let security_type = best_weight.to_security_type()?;
        debug!(?security_type, "Selected security type");
        let handshake: Box<dyn SecurityHandshake<SecurityType>> = match security_type {
            SecurityType::RSA_AES => Box::new(RsaAesSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?),
            SecurityType::RSA_AES_UNENCRYPTED => {
                Box::new(RsaAesNeSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?)
            }
            SecurityType::TIGHT => Box::new(TightSecurityHandshake::new(auth_identity.try_into().ok()?)),
            SecurityType::MSLOGONII_AUTHENTICATION => {
                Box::new(MsLogon2SecurityHandshake::new(auth_identity.try_into().ok()?))
            }
            SecurityType::DIFFIE_HELLMAN_AUTHENTICATION => {
                auth_identity.username.as_ref()?;

                Box::new(DhSecurityHandshake::new(auth_identity.try_into().ok()?))
            }
            SecurityType::ARD_ASK_TO_OBSERVE => {
                auth_identity.username.as_ref()?;
                Box::new(AskToObserveSecurityHandshake::new(auth_identity.try_into().ok()?))
            }
            SecurityType::ARD_ASK_TO_CONTROL => {
                Box::new(AskToControlSecurityHandshake::new(auth_identity.try_into().ok()?))
            }
            SecurityType::ULTRA => Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into().ok()?,
                self.boxed_clone(),
                version,
            )),
            SecurityType::VENCRYPT => Box::new(VeNCryptSecurityHandshake::new(auth_identity.try_into().ok()?)),
            SecurityType::VNC_AUTHENTICATION => {
                Box::new(VncAuthenticationHandshake::new(auth_identity.try_into().ok()?))
            }
            SecurityType::NONE => Box::new(NoSecurityHandshake),
            _ => return None, // Unknown security type
        };
        Some(handshake)
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct SecurityTypeWeight(usize);

impl SecurityTypeWeight {
    fn from(security_type: &SecurityType) -> Option<Self> {
        let val = match security_type.to_owned() {
            SecurityType::NONE => Some(0),
            SecurityType::VNC_AUTHENTICATION => Some(1),
            SecurityType::ULTRA => Some(2),
            SecurityType::ARD_ASK_TO_CONTROL => Some(3),
            SecurityType::ARD_ASK_TO_OBSERVE => Some(4),
            SecurityType::DIFFIE_HELLMAN_AUTHENTICATION => Some(5),
            SecurityType::MSLOGONII_AUTHENTICATION => Some(6),
            SecurityType::TIGHT => Some(7),
            SecurityType::RSA_AES_UNENCRYPTED => Some(8),
            SecurityType::RSA_AES => Some(9),
            SecurityType::VENCRYPT => Some(10),
            _ => None, // Unknown security type
        };

        val.map(Self)
    }

    fn to_security_type(&self) -> Option<SecurityType> {
        match self.0 {
            0 => Some(SecurityType::NONE),
            1 => Some(SecurityType::VNC_AUTHENTICATION),
            2 => Some(SecurityType::ULTRA),
            3 => Some(SecurityType::ARD_ASK_TO_CONTROL),
            4 => Some(SecurityType::ARD_ASK_TO_OBSERVE),
            5 => Some(SecurityType::DIFFIE_HELLMAN_AUTHENTICATION),
            6 => Some(SecurityType::MSLOGONII_AUTHENTICATION),
            7 => Some(SecurityType::TIGHT),
            8 => Some(SecurityType::RSA_AES_UNENCRYPTED),
            9 => Some(SecurityType::RSA_AES),
            10 => Some(SecurityType::VENCRYPT),
            _ => None, // unknown security type
        }
    }
}

use ironvnc::ard_impl::{AskToControlSecurityHandshake, AskToObserveSecurityHandshake};
use ironvnc::connector::{ConnectorResult, GenericAuthIdentity, SecurityHandshake, SecuritySelector};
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
    ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
        debug!(?types, ?version, ?auth_identity, "Selecting security type");
        let security_type = types
            .iter()
            .filter_map(SecurityTypeWeight::from)
            .max()
            .and_then(SecurityTypeWeight::into_security_type);

        debug!(?security_type, "Selected security type");
        let handshake: Box<dyn SecurityHandshake<SecurityType>> = match security_type {
            Some(SecurityType::RSA_AES) => Box::new(RsaAesSecurityHandshake::new(auth_identity.try_into()?)?),
            Some(SecurityType::RSA_AES_UNENCRYPTED) => {
                Box::new(RsaAesNeSecurityHandshake::new(auth_identity.try_into()?)?)
            }
            Some(SecurityType::TIGHT) => Box::new(TightSecurityHandshake::new(auth_identity.try_into()?)),
            Some(SecurityType::MSLOGONII_AUTHENTICATION) => {
                Box::new(MsLogon2SecurityHandshake::new(auth_identity.try_into()?))
            }
            Some(SecurityType::DIFFIE_HELLMAN_AUTHENTICATION) => {
                Box::new(DhSecurityHandshake::new(auth_identity.try_into()?))
            }
            Some(SecurityType::ARD_ASK_TO_OBSERVE) => {
                Box::new(AskToObserveSecurityHandshake::new(auth_identity.try_into()?))
            }
            Some(SecurityType::ARD_ASK_TO_CONTROL) => {
                Box::new(AskToControlSecurityHandshake::new(auth_identity.try_into()?))
            }
            Some(SecurityType::ULTRA) => Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into()?,
                self.boxed_clone(),
                version,
            )),
            Some(SecurityType::VENCRYPT) => Box::new(VeNCryptSecurityHandshake::new(auth_identity.try_into()?)),
            Some(SecurityType::VNC_AUTHENTICATION) => {
                Box::new(VncAuthenticationHandshake::new(auth_identity.try_into()?))
            }
            Some(SecurityType::NONE) => Box::new(NoSecurityHandshake),
            _ => {
                return Ok(None);
            }
        };
        Ok(Some(handshake))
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
            SecurityType::RSA_AES_UNENCRYPTED => Some(7),
            SecurityType::RSA_AES => Some(8),
            SecurityType::VENCRYPT => Some(9),
            SecurityType::TIGHT => Some(10),
            _ => None, // Unknown security type
        };

        val.map(Self)
    }

    fn into_security_type(self) -> Option<SecurityType> {
        match self.0 {
            0 => Some(SecurityType::NONE),
            1 => Some(SecurityType::VNC_AUTHENTICATION),
            2 => Some(SecurityType::ULTRA),
            3 => Some(SecurityType::ARD_ASK_TO_CONTROL),
            4 => Some(SecurityType::ARD_ASK_TO_OBSERVE),
            5 => Some(SecurityType::DIFFIE_HELLMAN_AUTHENTICATION),
            6 => Some(SecurityType::MSLOGONII_AUTHENTICATION),
            7 => Some(SecurityType::RSA_AES_UNENCRYPTED),
            8 => Some(SecurityType::RSA_AES),
            9 => Some(SecurityType::VENCRYPT),
            10 => Some(SecurityType::TIGHT),
            _ => None, // unknown security type
        }
    }
}

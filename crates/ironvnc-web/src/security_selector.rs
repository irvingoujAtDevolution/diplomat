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

#[derive(Copy, Clone, Debug)]
pub struct WebSecuritySelector;

impl SecuritySelector for WebSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
        if types.contains(&SecurityType::VENCRYPT) {
            Some(Box::new(VeNCryptSecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::RSA_AES) {
            Some(Box::new(
                RsaAesSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
            ))
        } else if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
            Some(Box::new(
                RsaAesNeSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
            ))
        } else if types.contains(&SecurityType::TIGHT) {
            Some(Box::new(TightSecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
            Some(Box::new(MsLogon2SecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::DIFFIE_HELLMAN_AUTHENTICATION) && auth_identity.username.is_some() {
            Some(Box::new(DhSecurityHandshake::new(auth_identity.try_into().ok()?)))
        } else if types.contains(&SecurityType::ARD_ASK_TO_OBSERVE) && auth_identity.username.is_some() {
            Some(Box::new(AskToObserveSecurityHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::ARD_ASK_TO_CONTROL) && auth_identity.username.is_some() {
            Some(Box::new(AskToControlSecurityHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::ULTRA) {
            Some(Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into().ok()?,
                self.boxed_clone(),
                version,
            )))
        } else if types.contains(&SecurityType::VNC_AUTHENTICATION) && auth_identity.password.is_some() {
            Some(Box::new(VncAuthenticationHandshake::new(
                auth_identity.try_into().ok()?,
            )))
        } else if types.contains(&SecurityType::NONE) {
            Some(Box::new(NoSecurityHandshake))
        } else {
            None
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

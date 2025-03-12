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

#[derive(Copy, Clone, Debug)]
pub struct WebSecuritySelector;

impl SecuritySelector for WebSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        version: ProtocolVersion,
        auth_identity: &mut GenericAuthIdentity,
    ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
        if types.contains(&SecurityType::TIGHT) {
            Ok(Some(Box::new(TightSecurityHandshake::new(auth_identity.try_into()?))))
        } else if types.contains(&SecurityType::VENCRYPT) {
            Ok(Some(Box::new(VeNCryptSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::RSA_AES) {
            Ok(Some(Box::new(RsaAesSecurityHandshake::new(auth_identity.try_into()?)?)))
        } else if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
            Ok(Some(Box::new(RsaAesNeSecurityHandshake::new(
                auth_identity.try_into()?,
            )?)))
        } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
            Ok(Some(Box::new(MsLogon2SecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::DIFFIE_HELLMAN_AUTHENTICATION) && auth_identity.username.is_some() {
            Ok(Some(Box::new(DhSecurityHandshake::new(auth_identity.try_into()?))))
        } else if types.contains(&SecurityType::ARD_ASK_TO_OBSERVE) && auth_identity.username.is_some() {
            Ok(Some(Box::new(AskToObserveSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::ARD_ASK_TO_CONTROL) && auth_identity.username.is_some() {
            Ok(Some(Box::new(AskToControlSecurityHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::ULTRA) {
            Ok(Some(Box::new(UltraSecurityHandshake::new(
                auth_identity.try_into()?,
                self.boxed_clone(),
                version,
            ))))
        } else if types.contains(&SecurityType::VNC_AUTHENTICATION) && auth_identity.password.is_some() {
            Ok(Some(Box::new(VncAuthenticationHandshake::new(
                auth_identity.try_into()?,
            ))))
        } else if types.contains(&SecurityType::NONE) {
            Ok(Some(Box::new(NoSecurityHandshake)))
        } else {
            Ok(None)
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

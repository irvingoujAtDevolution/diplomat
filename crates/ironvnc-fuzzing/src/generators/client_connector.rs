use arbitrary::{Arbitrary, Unstructured};
use ironard_impl::{AskToControlSecurityHandshake, AskToObserveSecurityHandshake};
use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
use irontightvnc_impl::{TightSecurityHandshake, TightServerInitDecoder};
use irontightvnc_pdu::TightServerInit;
use ironultravnc_impl::{MsLogon2SecurityHandshake, UltraArbitraryHandshake, UltraSecurityHandshake};
use ironvencrypt_impl::VeNCryptSecurityHandshake;
use ironvnc_connector::{
    ClientConnector, ClientConnectorState, ConnectorResult, GenericAuthIdentity, SecurityHandshake, SecuritySelector,
    ServerInitDecoder,
};
use ironvnc_core::{IntoOwned, SecurityType};
use ironvnc_rfbext_impl::DhSecurityHandshake;
use ironvnc_rfc6143_impl::{NoSecurityHandshake, Rfc6143ServerInitDecoder, VncAuthenticationHandshake};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143ServerInit, ServerInit};

#[derive(Debug)]
pub struct Input<'a> {
    pub connector: ClientConnector,
    pub payload: &'a [u8],
}

impl<'arbitrary> arbitrary::Arbitrary<'arbitrary> for Input<'arbitrary> {
    fn arbitrary(u: &mut Unstructured<'arbitrary>) -> arbitrary::Result<Self> {
        Ok(Input {
            connector: ArbitraryClientConnector::arbitrary(u)?.0,
            payload: arbitrary::Arbitrary::arbitrary(u)?,
        })
    }
}

#[derive(Copy, Clone, Debug)]
pub struct FuzzingSecuritySelector;

impl SecuritySelector for FuzzingSecuritySelector {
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

struct ArbitraryClientConnector(ClientConnector);

impl<'a> Arbitrary<'a> for ArbitraryClientConnector {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(ArbitraryClientConnector(ClientConnector {
            state: ArbitraryClientConnectorState::arbitrary(u)?.0,
            security_selector: Box::new(FuzzingSecuritySelector),
            auth_identity: arbitrary::Arbitrary::arbitrary(u)?,
        }))
    }
}

struct ArbitraryClientConnectorState(ClientConnectorState);

impl<'a> Arbitrary<'a> for ArbitraryClientConnectorState {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        let state = match u.int_in_range(0..=6)? {
            0 => ClientConnectorState::Failed,
            1 => ClientConnectorState::ExchangeVersion,
            2 => ClientConnectorState::ExchangeSecurity {
                version: arbitrary::Arbitrary::arbitrary(u)?,
            },
            3 => ClientConnectorState::SecurityHandshake {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                handshake: ArbitrarySecurityHandshake::arbitrary(u)?.0,
            },
            4 => ClientConnectorState::WaitForSecurityResult {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                server_init_decoder: ArbitraryServerInitDecoder::arbitrary(u)?.0,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
            },
            5 => ClientConnectorState::WaitForServerInit {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                server_init_decoder: ArbitraryServerInitDecoder::arbitrary(u)?.0,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
            },
            6 => ClientConnectorState::Connected {
                version: arbitrary::Arbitrary::arbitrary(u)?,
                security: arbitrary::Arbitrary::arbitrary(u)?,
                authenticated_data: arbitrary::Arbitrary::arbitrary(u)?,
                server_init: ArbitraryServerInit::arbitrary(u)?.0,
            },
            _ => unreachable!(),
        };

        Ok(ArbitraryClientConnectorState(state))
    }
}

struct ArbitrarySecurityHandshake(Box<dyn SecurityHandshake<SecurityType>>);

impl<'a> Arbitrary<'a> for ArbitrarySecurityHandshake {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(11)? {
            0 => Ok(ArbitrarySecurityHandshake(
                Box::new(NoSecurityHandshake) as Box<dyn SecurityHandshake<SecurityType>>
            )),
            1 => Ok(ArbitrarySecurityHandshake(
                Box::new(UltraSecurityHandshake::arbitrary::<UltraArbitraryHandshakeGenerator>(
                    u,
                    Box::new(FuzzingSecuritySelector),
                )?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            2 => Ok(ArbitrarySecurityHandshake(
                Box::new(VncAuthenticationHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            3 => Ok(ArbitrarySecurityHandshake(
                Box::new(DhSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>
            )),
            4 => Ok(ArbitrarySecurityHandshake(
                Box::new(AskToControlSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            5 => Ok(ArbitrarySecurityHandshake(
                Box::new(AskToObserveSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            6 => Ok(ArbitrarySecurityHandshake(
                Box::new(TightSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            7 => Ok(ArbitrarySecurityHandshake(
                Box::new(RsaAesNeSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            8 => Ok(ArbitrarySecurityHandshake(
                Box::new(RsaAesSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            9 => Ok(ArbitrarySecurityHandshake(
                Box::new(MsLogon2SecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            10 => Ok(ArbitrarySecurityHandshake(
                Box::new(VeNCryptSecurityHandshake::arbitrary(u)?) as Box<dyn SecurityHandshake<SecurityType>>,
            )),
            _ => unreachable!(),
        }
    }
}

// The same as the function above, but without generating UltraSecurityHandshake,
// so we don't have a chance to hit a recursion.
struct UltraArbitraryHandshakeGenerator;
impl UltraArbitraryHandshake for UltraArbitraryHandshakeGenerator {
    fn arbitrary_handshake(u: &mut Unstructured) -> arbitrary::Result<Box<dyn SecurityHandshake<SecurityType>>> {
        match u.choose_index(10)? {
            0 => Ok(Box::new(NoSecurityHandshake)),
            1 => Ok(Box::new(VncAuthenticationHandshake::arbitrary(u)?)),
            2 => Ok(Box::new(DhSecurityHandshake::arbitrary(u)?)),
            3 => Ok(Box::new(AskToControlSecurityHandshake::arbitrary(u)?)),
            4 => Ok(Box::new(AskToObserveSecurityHandshake::arbitrary(u)?)),
            5 => Ok(Box::new(TightSecurityHandshake::arbitrary(u)?)),
            6 => Ok(Box::new(RsaAesNeSecurityHandshake::arbitrary(u)?)),
            7 => Ok(Box::new(RsaAesSecurityHandshake::arbitrary(u)?)),
            8 => Ok(Box::new(MsLogon2SecurityHandshake::arbitrary(u)?)),
            9 => Ok(Box::new(VeNCryptSecurityHandshake::arbitrary(u)?)),
            _ => unreachable!(),
        }
    }
}

struct ArbitraryServerInitDecoder(Box<dyn ServerInitDecoder>);

impl<'a> Arbitrary<'a> for ArbitraryServerInitDecoder {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(2)? {
            0 => Ok(ArbitraryServerInitDecoder(Box::new(Rfc6143ServerInitDecoder))),
            1 => Ok(ArbitraryServerInitDecoder(Box::new(TightServerInitDecoder))),
            _ => unreachable!(),
        }
    }
}

struct ArbitraryServerInit(Box<dyn ServerInit>);

impl<'a> Arbitrary<'a> for ArbitraryServerInit {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(2)? {
            0 => Ok(ArbitraryServerInit(Box::new(
                Rfc6143ServerInit::arbitrary(u)?.into_owned(),
            ))),
            1 => Ok(ArbitraryServerInit(Box::new(
                TightServerInit::arbitrary(u)?.into_owned(),
            ))),
            _ => unreachable!(),
        }
    }
}

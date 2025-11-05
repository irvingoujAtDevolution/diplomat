use arbitrary::{Arbitrary, Unstructured};
use ironard_impl::{ArdServerInitDecoder, AskToControlSecurityHandshake, AskToObserveSecurityHandshake};
use ironard_pdu::ArdServerInit;
use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
use irontightvnc_impl::{TightSecurityHandshake, TightServerInitDecoder};
use irontightvnc_pdu::TightServerInit;
use ironultravnc_impl::{MsLogon2SecurityHandshake, UltraArbitraryHandshake, UltraSecurityHandshake};
use ironvencrypt_impl::VeNCryptSecurityHandshake;
use ironvnc_cfg::{IronClientInitCreator, IronSecuritySelector, IronServerInitDecoderProvider};
use ironvnc_connector::{ClientConnector, ClientConnectorState, SecurityHandshake, ServerInitDecoder};
use ironvnc_core::{IntoOwned as _, SecurityType};
use ironvnc_rfbext_impl::DhSecurityHandshake;
use ironvnc_rfc6143_impl::{NoSecurityHandshake, Rfc6143ServerInitDecoder, VncAuthenticationHandshake};
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143ServerInit, ServerInit};

#[derive(Debug)]
pub struct Input<'a> {
    pub connector: ClientConnector,
    pub payload: &'a [u8],
}

impl<'arbitrary> Arbitrary<'arbitrary> for Input<'arbitrary> {
    fn arbitrary(u: &mut Unstructured<'arbitrary>) -> arbitrary::Result<Self> {
        Ok(Input {
            connector: ArbitraryClientConnector::arbitrary(u)?.0,
            payload: Arbitrary::arbitrary(u)?,
        })
    }
}

struct ArbitraryClientConnector(ClientConnector);

impl<'a> Arbitrary<'a> for ArbitraryClientConnector {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        Ok(ArbitraryClientConnector(ClientConnector {
            state: ArbitraryClientConnectorState::arbitrary(u)?.0,
            security_selector: Box::new(IronSecuritySelector),
            auth_identity: Arbitrary::arbitrary(u)?,
            client_init_creator: Box::new(IronClientInitCreator),
            server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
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
                version: Arbitrary::arbitrary(u)?,
            },
            3 => ClientConnectorState::SecurityHandshake {
                version: Arbitrary::arbitrary(u)?,
                handshake: ArbitrarySecurityHandshake::arbitrary(u)?.0,
            },
            4 => ClientConnectorState::WaitForSecurityResult {
                version: Arbitrary::arbitrary(u)?,
                security: Arbitrary::arbitrary(u)?,
                authenticated_data: Arbitrary::arbitrary(u)?,
            },
            5 => ClientConnectorState::WaitForServerInit {
                version: Arbitrary::arbitrary(u)?,
                security: Arbitrary::arbitrary(u)?,
                server_init_decoder: ArbitraryServerInitDecoder::arbitrary(u)?.0,
                authenticated_data: Arbitrary::arbitrary(u)?,
            },
            6 => ClientConnectorState::Connected {
                version: Arbitrary::arbitrary(u)?,
                security: Arbitrary::arbitrary(u)?,
                authenticated_data: Arbitrary::arbitrary(u)?,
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
                    Box::new(IronSecuritySelector),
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
    fn arbitrary_handshake(u: &mut Unstructured<'_>) -> arbitrary::Result<Box<dyn SecurityHandshake<SecurityType>>> {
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
        match u.choose_index(3)? {
            0 => Ok(ArbitraryServerInitDecoder(Box::new(Rfc6143ServerInitDecoder))),
            1 => Ok(ArbitraryServerInitDecoder(Box::new(TightServerInitDecoder))),
            2 => Ok(ArbitraryServerInitDecoder(Box::new(ArdServerInitDecoder))),
            _ => unreachable!(),
        }
    }
}

struct ArbitraryServerInit(Box<dyn ServerInit>);

impl<'a> Arbitrary<'a> for ArbitraryServerInit {
    fn arbitrary(u: &mut Unstructured<'a>) -> arbitrary::Result<Self> {
        match u.choose_index(3)? {
            0 => Ok(ArbitraryServerInit(Box::new(
                Rfc6143ServerInit::arbitrary(u)?.into_owned(),
            ))),
            1 => Ok(ArbitraryServerInit(Box::new(
                TightServerInit::arbitrary(u)?.into_owned(),
            ))),
            2 => Ok(ArbitraryServerInit(Box::new(ArdServerInit::arbitrary(u)?.into_owned()))),
            _ => unreachable!(),
        }
    }
}

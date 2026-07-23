use ironvnc_cfg::{
    IronClientInitCreator, IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
};
use ironvnc_connector::{ClientConnector, ClientConnectorState, SecurityHandshake, SecurityResultDecoderProvider as _};
use ironvnc_core::SecurityType;
use ironvnc_rfbext_impl::{DhAuthIdentity, DhSecurityHandshake};
use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};
use proptest::prelude::*;
use proptest::strategy::LazyJust;

use crate::rand::DummyRand;
use crate::rfb::{protocol_version, server_init, server_init_decoder, valid_security_type_v37};

#[expect(
    clippy::as_conversions,
    reason = "`as` used here to help the compiler to infer target type"
)]
pub fn security_handshake() -> impl Strategy<Value = Box<dyn SecurityHandshake<SecurityType>>> {
    prop_oneof![
        LazyJust::new(|| Box::new(NoSecurityHandshake) as Box<_>),
        LazyJust::new(|| Box::new(VncAuthenticationHandshake::new(Default::default())) as Box<_>),
        LazyJust::new(|| Box::new(DhSecurityHandshake::new(DhAuthIdentity {
            username: Default::default(),
            password: Default::default(),
            rand: Box::<DummyRand>::default(),
        })) as Box<_>),
    ]
    .no_shrink()
}

pub fn exchange_version_state() -> impl Strategy<Value = ClientConnectorState> {
    LazyJust::new(|| ClientConnectorState::ExchangeVersion)
}

pub fn exchange_security_state() -> impl Strategy<Value = ClientConnectorState> {
    protocol_version().prop_map(|version| ClientConnectorState::ExchangeSecurity { version })
}

pub fn security_handshake_state() -> impl Strategy<Value = ClientConnectorState> {
    (protocol_version(), security_handshake())
        .prop_map(|(version, handshake)| ClientConnectorState::SecurityHandshake { version, handshake })
}

pub fn wait_for_security_result_state() -> impl Strategy<Value = ClientConnectorState> {
    (protocol_version(), valid_security_type_v37()).prop_map(|(version, security)| {
        let security_result_decoder = IronSecurityResultDecoderProvider.create(version, security);
        ClientConnectorState::WaitForSecurityResult {
            version,
            security,
            authenticated_data: None,
            security_result_decoder,
        }
    })
}

pub fn wait_for_server_init_state() -> impl Strategy<Value = ClientConnectorState> {
    (protocol_version(), valid_security_type_v37(), server_init_decoder()).prop_map(
        |(version, security, server_init_decoder)| ClientConnectorState::WaitForServerInit {
            version,
            security,
            server_init_decoder,
            authenticated_data: None,
        },
    )
}

pub fn connected_state() -> impl Strategy<Value = ClientConnectorState> {
    (protocol_version(), valid_security_type_v37(), server_init()).prop_map(|(version, security, server_init)| {
        ClientConnectorState::Connected {
            version,
            security,
            server_init,
            authenticated_data: None,
        }
    })
}

pub fn any_client_connector_state() -> impl Strategy<Value = ClientConnectorState> {
    prop_oneof![
        exchange_version_state(),
        exchange_security_state(),
        security_handshake_state(),
        wait_for_security_result_state(),
        wait_for_server_init_state(),
        connected_state(),
    ]
    .no_shrink()
}

pub fn exchange_version_connector() -> impl Strategy<Value = ClientConnector> {
    exchange_version_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn exchange_security_connector() -> impl Strategy<Value = ClientConnector> {
    exchange_security_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn security_handshake_connector() -> impl Strategy<Value = ClientConnector> {
    security_handshake_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn wait_for_security_result_connector() -> impl Strategy<Value = ClientConnector> {
    wait_for_security_result_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn wait_for_server_init_connector() -> impl Strategy<Value = ClientConnector> {
    wait_for_server_init_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn connected_connector() -> impl Strategy<Value = ClientConnector> {
    connected_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

pub fn any_client_connector() -> impl Strategy<Value = ClientConnector> {
    any_client_connector_state().prop_map(|state| ClientConnector {
        state,
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    })
}

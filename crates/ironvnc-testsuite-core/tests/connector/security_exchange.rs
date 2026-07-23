use ironvnc_cfg::{
    IronClientInitCreator, IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
};
use ironvnc_connector::{ClientConnector, Sequence as _};
use ironvnc_core::{Decode as _, Hint, SecurityType, StaticHint as _, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::{
    OwnedSecurityChoiceV33, OwnedSecurityListV37, ProtocolVersion, SecurityChoiceV33, SecurityChoiceV37,
    SecurityListV37,
};
use ironvnc_testsuite_core::rfb::{payload, protocol_version, vnc_string};
use proptest::prelude::*;
use proptest::strategy::LazyJust;

pub(super) fn security_list_v37_supported_types() -> impl Strategy<Value = OwnedSecurityListV37> {
    prop_oneof![
        Just(SecurityListV37::Success {
            security_types: vec![SecurityType::NONE],
        }),
        vnc_string().prop_map(|reason| SecurityListV37::Failure { reason }),
    ]
}

pub(super) fn security_choice_v33_supported_type() -> impl Strategy<Value = OwnedSecurityChoiceV33> {
    prop_oneof![
        Just(SecurityChoiceV33::Success {
            security_type: SecurityType::NONE,
        }),
        vnc_string().prop_map(|reason| SecurityChoiceV33::Failure { reason }),
    ]
}

pub(super) fn security_exchange_strategy() -> impl Strategy<Value = (ClientConnector, &'static dyn Hint, Vec<u8>)> {
    protocol_version().prop_flat_map(|version| {
        let into_connector = move || ClientConnector {
            state: ironvnc_connector::ClientConnectorState::ExchangeSecurity { version },
            security_selector: Box::new(IronSecuritySelector),
            auth_identity: Default::default(),
            client_init_creator: Box::new(IronClientInitCreator),
            server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
            security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
        };

        if version >= ProtocolVersion::V3_7 {
            (
                LazyJust::new(into_connector),
                Just(SecurityListV37::HINT),
                payload(security_list_v37_supported_types())
                    .prop_map(|(_, payload)| payload)
                    .boxed(),
            )
        } else {
            (
                LazyJust::new(into_connector),
                Just(SecurityChoiceV33::HINT),
                payload(security_choice_v33_supported_type())
                    .prop_map(|(_, payload)| payload)
                    .boxed(),
            )
        }
    })
}

#[test]
fn security_exchange() {
    proptest!(|((mut connector, _message_name, payload) in security_exchange_strategy())| {
        let version = connector.version().expect("vnc_version");
        assert!(connector.state.is_exchange_security());

        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
        //= type=test
        //# Once the protocol version has been decided, the server and client
        //# must agree on the type of security to be used on the connection.

        let mut out = WriteBuf::new();

        match connector.step(&payload, &mut out) {
            Ok(written) => {
                let security_type = connector.security_type().expect("security type");

                if security_type == SecurityType::NONE {
                    assert!(connector.state.is_wait_for_security_result());
                } else {
                    assert!(connector.state.is_security_handshake());
                }

                if version >= ProtocolVersion::V3_7 {
                    //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
                    //= type=test
                    //# If the server listed at least one valid security type supported by
                    //# the client, the client sends back a single byte indicating which
                    //# security type is to be used on the connection

                    assert_ne!(written, 0);
                    let client_choice = SecurityChoiceV37::decode(out.filled()).expect("client choice response");
                    assert_eq!(client_choice.security_type, security_type);
                } else {
                    assert_eq!(written, 0);
                }
            }
            Err(e) => {
                //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.2
                //= type=test
                //# If number-of-security-types is zero, then for some reason the
                //# connection failed (e.g., the server cannot support the desired
                //# protocol version).

                assert!(e.report().to_string().contains("connection failed"));
            }
        }
    })
}

use ironvnc_cfg::{
    IronClientInitCreator, IronSecurityResultDecoderProvider, IronSecuritySelector, IronServerInitDecoderProvider,
};
use ironvnc_connector::{ClientConnector, ClientConnectorState, SecurityResultDecoderProvider as _, Sequence as _};
use ironvnc_core::SecurityType;
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;

/// A failed `SecurityResult` encoded as the bare 4-byte status (no reason string).
const BARE_FAILED_STATUS: &[u8] = &[0, 0, 0, 1];

fn wait_for_security_result(version: ProtocolVersion) -> ClientConnector {
    let security = SecurityType::DIFFIE_HELLMAN_AUTHENTICATION;
    let security_result_decoder = IronSecurityResultDecoderProvider.create(version, security);
    ClientConnector {
        state: ClientConnectorState::WaitForSecurityResult {
            version,
            security,
            authenticated_data: None,
            security_result_decoder,
        },
        security_selector: Box::new(IronSecuritySelector),
        auth_identity: Default::default(),
        client_init_creator: Box::new(IronClientInitCreator),
        server_init_decoder_provider: Box::new(IronServerInitDecoderProvider),
        security_result_decoder_provider: Box::new(IronSecurityResultDecoderProvider),
    }
}

/// Regression: ARD (protocol 003.889) uses the RFB 3.3 bare-u32 `SecurityResult`, not the 3.8 form
/// that carries a reason string. Because `003.889` sorts above `003.008`, treating it as 3.8 made
/// the client wait for reason bytes the ARD server never sends — hanging the handshake on e.g. a
/// wrong password. The bare failed status must therefore be recognized as a complete 4-byte frame.
#[test]
fn ard_security_result_is_a_complete_bare_status() {
    let connector = wait_for_security_result(ProtocolVersion::V_ARD);
    let info = connector
        .next_frame_info()
        .expect("a security-result frame is expected");
    assert_eq!(info.frame_length(BARE_FAILED_STATUS).unwrap(), Some(4));
}

/// Contrast: a genuine RFB 3.8 server does carry a reason string, so the bare 4-byte failed status
/// is not yet a complete frame and the client correctly waits for the rest.
#[test]
fn rfb38_security_result_expects_a_reason() {
    let connector = wait_for_security_result(ProtocolVersion::V3_8);
    let info = connector
        .next_frame_info()
        .expect("a security-result frame is expected");
    assert_eq!(info.frame_length(BARE_FAILED_STATUS).unwrap(), None);
}

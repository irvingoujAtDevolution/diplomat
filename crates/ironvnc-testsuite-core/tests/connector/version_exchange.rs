use ironvnc_connector::Sequence as _;
use ironvnc_core::{Decode as _, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_testsuite_core::connector::*;
use ironvnc_testsuite_core::rfb::{payload, protocol_version};
use proptest::prelude::*;

#[test]
fn standard_version_handshake() {
    proptest!(|(mut connector in exchange_version_connector(), (server_version, payload) in payload(protocol_version()))| {
        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
        //= type=test
        //# Handshaking begins by the server sending the client a ProtocolVersion
        //# message.  This lets the client know which is the highest RFB protocol
        //# version number supported by the server.
        assert!(connector.state.is_exchange_version());
        assert_eq!(connector.next_frame_info().expect("hint").hint().as_str(), "ProtocolVersion");

        let mut out = WriteBuf::new();
        connector.step(&payload, &mut out).expect("connector step");
        assert!(connector.state.is_exchange_security());
        let response = out.filled();

        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
        //= type=test
        //# The client then replies with
        //# a similar message giving the version number of the protocol that
        //# should actually be used (which may be different to that quoted by the
        //# server).
        let client_version = ProtocolVersion::decode(response).expect("client version response");
        assert_eq!(client_version, connector.version().expect("VNC version"));

        //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
        //= type=test
        //# A client should never request a protocol version higher
        //# than that offered by the server. It is intended that both clients
        //# and servers may provide some level of backwards compatibility by this
        //# mechanism.
        assert!(client_version <= server_version);
    })
}

pub(super) fn strange_version() -> impl Strategy<Value = ProtocolVersion> {
    "[0-9]{3}\\.[0-9]{3}"
        .prop_map(|version| {
            ProtocolVersion::new(
                &version
                    .as_bytes()
                    .try_into()
                    .expect("version string always fits 7 bytes"),
            )
        })
        .no_shrink()
}

#[test]
fn strange_version_handshake() {
    proptest!(|(mut connector in exchange_version_connector(), (server_version, payload) in payload(strange_version()))| {
        assert!(connector.state.is_exchange_version());
        assert_eq!(connector.next_frame_info().expect("hint").hint().as_str(), "ProtocolVersion");

        let mut out = WriteBuf::new();
        connector.step(&payload, &mut out).expect("connector step");
        assert!(connector.state.is_exchange_security());

        let vnc_version = connector.version().expect("VNC version");

        match server_version {
            ProtocolVersion::V3_3 | ProtocolVersion::V3_7 | ProtocolVersion::V3_8 | ProtocolVersion::V_ARD  => assert_eq!(vnc_version, server_version),
            // If server is RealVNC(protocol version 005.000), we have to respond with 003.008
            ProtocolVersion::V_REALVNC => assert_eq!(ProtocolVersion::V3_8, vnc_version),
            //= https://www.rfc-editor.org/rfc/rfc6143#section-7.1.1
            //= type=test
            //# Other version numbers are reported by some servers and clients,
            //# but should be interpreted as 3.3 since they do not implement the
            //# different handshake in 3.7 or 3.8.
            _other => assert_eq!(vnc_version, ProtocolVersion::V3_3),
        }
    })
}

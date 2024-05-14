use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::BytesMut;
use ironultravnc_pdu::mslogon2::MsLogon2DhChallenge;
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_connector::{ClientConnector, GenericAuthIdentity};
use ironvnc_core::{BitsPerPixel, Encode, GetHint, PixelFormat, Secret, SecurityType, VncStr};
use ironvnc_rfc6143_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{OwnedServerInit, ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge};
use rand_core::OsRng;
use rstest::rstest;

struct MockStream {
    idx: usize,
    msg_queue: Vec<BytesMut>,
}

impl MockStream {
    fn new() -> Self {
        Self {
            idx: 0,
            msg_queue: Vec::new(),
        }
    }

    fn with<M: Encode + GetHint>(mut self, message: M) -> Self {
        let mut dst = BytesMut::new();
        ironvnc_core::encode_frame(&message, &mut dst).unwrap_or_else(|_| panic!("{:?}", message.hint().as_str()));
        self.msg_queue.push(dst);
        self
    }
}

impl AsyncRead for MockStream {
    fn poll_read(mut self: Pin<&mut Self>, _cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let idx = self.idx;

        if let Some(message) = self.msg_queue.get_mut(idx) {
            assert!(!message.is_empty());

            let amount = std::cmp::min(buf.remaining(), message.len());
            let to_copy = message.split_to(amount);
            buf.put_slice(&to_copy);

            if message.is_empty() {
                self.idx += 1;
            }
        }

        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for MockStream {
    fn poll_write(self: Pin<&mut Self>, _: &mut Context<'_>, buf: &[u8]) -> Poll<Result<usize, std::io::Error>> {
        Poll::Ready(Ok(buf.len()))
    }

    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Result<(), std::io::Error>> {
        Poll::Ready(Ok(()))
    }
}

mod security_selectors {
    use ironultravnc_impl::{MsLogon2SecurityHandshake, UltraSecurityHandshake};
    use ironvencrypt_impl::VeNCryptSecurityHandshake;
    use ironvnc_connector::{GenericAuthIdentity, SecurityHandshake, SecuritySelector};
    use ironvnc_core::SecurityType;
    use ironvnc_rfbext_impl::DhSecurityHandshake;
    use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};
    use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;

    macro_rules! create_security_selector {
        ($name:ident, $security:ty, $security_type:expr) => {
            #[derive(Debug)]
            pub struct $name;

            impl SecuritySelector for $name {
                fn select_security(
                    &self,
                    types: &[SecurityType],
                    _: ProtocolVersion,
                    auth_identity: &mut GenericAuthIdentity,
                ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
                    if types.contains(&$security_type) {
                        Some(Box::new(<$security>::new(auth_identity.try_into().ok()?)))
                    } else {
                        None
                    }
                }

                fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
                    Box::new(Self)
                }
            }
        };
    }

    create_security_selector!(NoSecuritySelector, NoSecurityHandshake, SecurityType::NONE);
    create_security_selector!(
        VncAuthenticationSecuritySelector,
        VncAuthenticationHandshake,
        SecurityType::VNC_AUTHENTICATION
    );
    create_security_selector!(
        DhSecuritySelector,
        DhSecurityHandshake,
        SecurityType::DIFFIE_HELLMAN_AUTHENTICATION
    );

    #[derive(Debug)]
    pub struct UltraSecuritySelector;

    impl SecuritySelector for UltraSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            version: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
            if types.contains(&SecurityType::ULTRA) {
                Some(Box::new(UltraSecurityHandshake::new(
                    auth_identity.try_into().ok()?,
                    self.boxed_clone(),
                    version,
                )))
            } else if types.contains(&SecurityType::VNC_AUTHENTICATION) {
                Some(Box::new(VncAuthenticationHandshake::new(
                    auth_identity.try_into().ok()?,
                )))
            } else {
                None
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }

    #[derive(Debug)]
    pub struct MsLogon2SecuritySelector;

    impl SecuritySelector for MsLogon2SecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            version: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
            if types.contains(&SecurityType::ULTRA) {
                Some(Box::new(UltraSecurityHandshake::new(
                    auth_identity.try_into().ok()?,
                    self.boxed_clone(),
                    version,
                )))
            } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
                Some(Box::new(MsLogon2SecurityHandshake::new(auth_identity.try_into().ok()?)))
            } else {
                None
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }

    create_security_selector!(
        VeNCryptSecuritySelector,
        VeNCryptSecurityHandshake,
        SecurityType::VENCRYPT
    );
}

use ironultravnc_pdu::UltraAuthRepeat;
use security_selectors::*;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

fn server_init() -> OwnedServerInit {
    ServerInit {
        framebuffer_width: 600,
        framebuffer_height: 600,
        pixel_format: PixelFormat {
            bits_per_pixel: BitsPerPixel::Bpp32,
            depth: 24,
            big_endian: false,
            true_color: true,
            red_max: 255,
            green_max: 255,
            blue_max: 255,
            red_shift: 16,
            green_shift: 8,
            blue_shift: 0,
        },
        name: VncStr::from_static(b"some name"),
    }
}

struct TestCase {
    stream: MockStream,
    connector: ClientConnector,
    result: ConnectionResult,
}

fn v38_no_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::NONE],
            })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(Default::default(), Box::new(NoSecuritySelector)),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::NONE,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v33_no_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_3)
            .with(SecurityChoiceV33::Success {
                security_type: SecurityType::NONE,
            })
            .with(SecurityResultV33::Ok)
            .with(server_init()),
        connector: ClientConnector::new(Default::default(), Box::new(NoSecuritySelector)),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::NONE,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v33_vnc_authentication_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_3)
            .with(SecurityChoiceV33::Success {
                security_type: SecurityType::VNC_AUTHENTICATION,
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV33::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(VncAuthenticationSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::VNC_AUTHENTICATION,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vnc_authentication_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VNC_AUTHENTICATION, SecurityType::NONE],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(VncAuthenticationSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VNC_AUTHENTICATION,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v3_889_dh_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V_ARD)
            .with(SecurityListV37::Success {
                security_types: vec![
                    SecurityType::DIFFIE_HELLMAN_AUTHENTICATION,
                    SecurityType::VNC_AUTHENTICATION,
                    SecurityType::NONE,
                ],
            })
            .with(DhChallenge {
                generator: 2,
                prime_modulus: [
                    255_u8, 255, 255, 255, 255, 255, 255, 255, 201, 15, 218, 162, 33, 104, 194, 52, 196, 198, 98, 139,
                    128, 220, 28, 209, 41, 2, 78, 8, 138, 103, 204, 116, 2, 11, 190, 166, 59, 19, 155, 34, 81, 74, 8,
                    121, 142, 52, 4, 221, 239, 149, 25, 179, 205, 58, 67, 27, 48, 43, 10, 109, 242, 95, 20, 55, 79,
                    225, 53, 109, 109, 81, 194, 69, 228, 133, 181, 118, 98, 94, 126, 198, 244, 76, 66, 233, 166, 55,
                    237, 107, 11, 255, 92, 182, 244, 6, 183, 237, 238, 56, 107, 251, 90, 137, 159, 165, 174, 159, 36,
                    17, 124, 75, 31, 230, 73, 40, 102, 81, 236, 230, 83, 129, 255, 255, 255, 255, 255, 255, 255, 255,
                ]
                .as_slice()
                .into(),
                public_value: [
                    54_u8, 239, 34, 212, 108, 235, 69, 97, 247, 154, 30, 181, 98, 137, 17, 63, 218, 44, 5, 93, 135,
                    179, 34, 223, 38, 220, 107, 50, 209, 9, 204, 37, 51, 103, 55, 112, 80, 111, 64, 224, 121, 53, 50,
                    144, 175, 181, 11, 189, 221, 248, 59, 206, 29, 207, 103, 204, 148, 117, 2, 56, 232, 151, 149, 237,
                    81, 119, 89, 162, 247, 54, 204, 181, 72, 116, 84, 137, 123, 101, 65, 26, 12, 175, 207, 131, 106,
                    84, 210, 29, 81, 129, 193, 14, 38, 238, 239, 221, 189, 33, 236, 50, 223, 10, 146, 158, 121, 62,
                    220, 20, 195, 108, 189, 200, 191, 92, 181, 6, 64, 142, 177, 211, 126, 183, 32, 116, 139, 13, 98,
                    209,
                ]
                .as_slice()
                .into(),
            })
            .with(SecurityResultV33::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(DhSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V_ARD,
            security: SecurityType::DIFFIE_HELLMAN_AUTHENTICATION,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_ultra_authentication() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![
                    SecurityType::ULTRA,
                    SecurityType::from(117),
                    SecurityType::VNC_AUTHENTICATION,
                ],
            })
            .with(UltraAuthRepeat)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VNC_AUTHENTICATION],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(UltraSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::ULTRA,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_mslogon2_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![
                    SecurityType::ULTRA,
                    SecurityType::from(117),
                    SecurityType::VNC_AUTHENTICATION,
                ],
            })
            .with(UltraAuthRepeat)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::MSLOGONII_AUTHENTICATION],
            })
            .with(MsLogon2DhChallenge {
                generator: [0, 0, 0, 0, 0, 1, 0, 1],
                modulus: [0, 0, 0, 0, 0x25, 0x18, 0x26, 0x17],
                public_value: [0, 0, 0, 0, 0x0e, 0x12, 0xd0, 0xf5],
            })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(MsLogon2SecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::ULTRA,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_none_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::None],
            })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_vnc_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::Vnc],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_plain_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::Plain],
            })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_x509_none_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::X509None],
            })
            .with(VeNCryptAcknowledgment { ack: 1 })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_x509_vnc_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::X509Vnc],
            })
            .with(VeNCryptAcknowledgment { ack: 1 })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_x509_plain_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::VENCRYPT],
            })
            .with(VeNCryptProtocolVersion {
                major_version: 0,
                minor_version: 2,
            })
            .with(VeNCryptAcknowledgment { ack: 0 })
            .with(VeNCryptSecuritySubtypeList {
                security_subtypes: vec![VeNCryptSecuritySubtype::X509Plain],
            })
            .with(VeNCryptAcknowledgment { ack: 1 })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: server_init(),
            authenticated_data: None,
        },
    }
}

#[rstest]
#[timeout(Duration::from_millis(100))]
#[case::v38_no_security(v38_no_security_case())]
#[case::v33_no_security(v33_no_security_case())]
#[case::v38_vnc_authentication(v38_vnc_authentication_security_case())]
#[case::v33_vnc_authentication(v33_vnc_authentication_security_case())]
#[case::v38_ard_authentication(v3_889_dh_security_case())]
#[case::v38_ultra_authentication(v38_ultra_authentication())]
#[case::v38_mslogon_authentication(v38_mslogon2_security_case())]
#[case::v38_vencrypt_none_security(v38_vencrypt_none_security_case())]
#[case::v38_vencrypt_vnc_security(v38_vencrypt_vnc_security_case())]
#[case::v38_vencrypt_plain_security(v38_vencrypt_plain_security_case())]
#[case::v38_vencrypt_x509_none_security(v38_vencrypt_x509_none_security_case())]
#[case::v38_vencrypt_x509_vnc_security(v38_vencrypt_x509_vnc_security_case())]
#[case::v38_vencrypt_x509_plain_security(v38_vencrypt_x509_plain_security_case())]
#[tokio::test]
async fn connect(#[case] test_case: TestCase) {
    let TestCase {
        stream,
        mut connector,
        result: expected_result,
        ..
    } = test_case;

    let mut framed = ironvnc_tokio::LocalTokioFramed::new(stream);

    let mut result = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .expect("connection result");

    loop {
        match result {
            ConnectionState::Connected(result) => {
                // Don't compare AuthenticatedData since It's computed using random data and so is different every run.
                assert_eq!(result.version, expected_result.version, "Version mismatch");
                assert_eq!(result.security, expected_result.security, "SecurityType mismatch");
                assert_eq!(result.server_init, expected_result.server_init, "ServerInit mismatch");
                break;
            }
            ConnectionState::TransportUpgrade(_) => {
                connector.mark_transport_as_upgraded();
            }
        }

        result = ironvnc_async::connector::connect(&mut framed, &mut connector)
            .await
            .expect("connection result");
    }
}

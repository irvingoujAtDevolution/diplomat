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
use rand::rngs::StdRng;
use rand_core::{OsRng, SeedableRng};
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
    use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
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

    #[derive(Debug)]
    pub struct RsaAesSecuritySelector;

    impl SecuritySelector for RsaAesSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> Option<Box<dyn SecurityHandshake<SecurityType>>> {
            if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
                Some(Box::new(
                    RsaAesNeSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
                ))
            } else if types.contains(&SecurityType::RSA_AES) {
                Some(Box::new(
                    RsaAesSecurityHandshake::new(auth_identity.try_into().ok()?).ok()?,
                ))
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

use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, PublicKeyExchange, RsaAesMessage};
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

fn v38_real_authentication_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V_REALVNC)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::RSA_AES_UNENCRYPTED, SecurityType::RSA_AES],
            })
            .with(PublicKeyExchange {
                modulus: [
                    154, 225, 160, 100, 142, 55, 174, 170, 14, 40, 127, 46, 122, 105, 188, 60, 132, 89, 112, 39, 144,
                    68, 243, 138, 26, 45, 1, 199, 49, 78, 169, 107, 149, 255, 75, 70, 155, 6, 115, 254, 228, 151, 58,
                    130, 214, 88, 194, 109, 40, 76, 56, 57, 61, 46, 147, 13, 42, 252, 152, 175, 56, 178, 5, 61, 254,
                    160, 148, 104, 85, 22, 176, 70, 165, 92, 220, 195, 15, 44, 193, 140, 56, 129, 183, 24, 116, 190,
                    49, 88, 176, 65, 26, 6, 129, 164, 67, 27, 143, 99, 66, 43, 222, 178, 179, 135, 64, 128, 231, 6, 29,
                    255, 200, 81, 157, 146, 203, 217, 162, 104, 49, 195, 252, 37, 163, 60, 114, 168, 219, 11, 39, 234,
                    226, 49, 84, 56, 58, 158, 210, 212, 8, 96, 12, 30, 194, 138, 201, 118, 46, 31, 69, 25, 201, 149,
                    189, 174, 117, 55, 16, 97, 218, 251, 254, 52, 71, 86, 197, 37, 180, 242, 17, 173, 227, 207, 97, 33,
                    43, 146, 81, 77, 145, 42, 186, 65, 228, 70, 44, 192, 62, 74, 5, 25, 169, 53, 87, 212, 223, 111,
                    254, 178, 224, 40, 200, 184, 222, 110, 50, 130, 248, 138, 189, 248, 158, 254, 17, 172, 7, 233, 187,
                    209, 72, 204, 109, 228, 227, 18, 85, 21, 177, 181, 112, 173, 31, 175, 235, 43, 252, 216, 5, 156,
                    41, 131, 22, 28, 56, 139, 39, 242, 64, 147, 81, 36, 104, 61, 50, 169, 172, 85,
                ]
                .as_slice()
                .into(),
                public_exponent: [
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1,
                ]
                .as_slice()
                .into(),
            })
            .with(ChallengeExchange {
                challenge: [
                    154, 180, 173, 161, 81, 144, 75, 203, 61, 115, 101, 130, 242, 193, 180, 201, 22, 130, 222, 221, 82,
                    113, 247, 70, 45, 247, 87, 168, 111, 219, 186, 180, 74, 147, 75, 115, 89, 89, 25, 73, 89, 45, 248,
                    167, 224, 122, 15, 5, 33, 138, 0, 20, 138, 98, 21, 114, 137, 175, 16, 48, 191, 76, 164, 190, 247,
                    8, 200, 15, 42, 188, 34, 188, 34, 85, 96, 90, 255, 156, 241, 186, 220, 184, 160, 77, 204, 18, 9,
                    16, 151, 65, 223, 220, 149, 45, 14, 125, 188, 236, 90, 72, 49, 171, 137, 67, 172, 160, 148, 28, 41,
                    135, 194, 80, 181, 73, 128, 255, 169, 95, 129, 19, 164, 254, 144, 23, 193, 11, 84, 8, 149, 115,
                    143, 236, 0, 253, 141, 186, 230, 32, 53, 25, 17, 31, 43, 208, 44, 75, 49, 63, 124, 13, 203, 35,
                    240, 138, 51, 110, 231, 34, 255, 235, 78, 105, 192, 155, 83, 42, 138, 157, 200, 213, 218, 213, 141,
                    136, 122, 246, 92, 225, 122, 7, 239, 42, 71, 185, 146, 105, 56, 39, 224, 246, 52, 175, 212, 230,
                    54, 67, 3, 154, 112, 166, 214, 68, 118, 234, 108, 236, 117, 85, 65, 24, 99, 9, 89, 174, 213, 182,
                    73, 218, 182, 202, 199, 222, 221, 57, 241, 39, 75, 228, 15, 246, 240, 131, 144, 218, 132, 112, 79,
                    157, 229, 70, 30, 151, 231, 72, 34, 190, 32, 98, 114, 108, 219, 24, 157, 84, 87, 50,
                ]
                .as_slice()
                .into(),
            })
            .with(RsaAesMessage {
                encrypted_message: [
                    158, 63, 245, 38, 148, 15, 190, 43, 186, 177, 131, 106, 89, 63, 206, 67, 22, 238, 37, 6, 206, 61,
                    50, 212, 253, 212, 214, 39, 39, 145, 191, 53, 227, 250, 37, 230,
                ]
                .as_slice()
                .into(),
            })
            .with(RsaAesMessage {
                encrypted_message: [105, 0, 82, 43, 55, 29, 97, 132, 96, 216, 141, 24, 153, 100, 171, 26, 23]
                    .as_slice()
                    .into(),
            })
            .with(SecurityResultV38::Ok)
            .with(server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                // Here we use the seeded random generator, so the generated values will be the same every time.
                rand: Some(Box::new(StdRng::seed_from_u64(123))),
            },
            Box::new(RsaAesSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::RSA_AES_UNENCRYPTED,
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
#[case::v38_real_authentication(v38_real_authentication_case())]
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

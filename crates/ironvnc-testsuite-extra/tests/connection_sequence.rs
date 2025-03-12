use std::time::Duration;

use ironultravnc_pdu::mslogon2::MsLogon2DhChallenge;
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_connector::{ClientConnector, ConnectorError, ConnectorErrorExt, ConnectorErrorKind, GenericAuthIdentity};
use ironvnc_core::{BitsPerPixel, PixelFormat, Secret, SecurityType, VncStr, VncString};
use ironvnc_rfc6143_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{Rfc6143OwnedServerInit, Rfc6143ServerInit, ServerInit};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge};
use num_bigint_dig::BigUint;
use rand::rngs::StdRng;
use rand_core::{OsRng, SeedableRng};
use rsa::RsaPrivateKey;
use rstest::rstest;

mod security_selectors {
    use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
    use irontightvnc_impl::TightSecurityHandshake;
    use ironultravnc_impl::{MsLogon2SecurityHandshake, UltraSecurityHandshake};
    use ironvencrypt_impl::VeNCryptSecurityHandshake;
    use ironvnc_connector::{ConnectorResult, GenericAuthIdentity, SecurityHandshake, SecuritySelector};
    use ironvnc_core::SecurityType;
    use ironvnc_rfbext_impl::DhSecurityHandshake;
    use ironvnc_rfc6143_impl::{NoSecurityHandshake, VncAuthenticationHandshake};
    use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
    use rsa::RsaPrivateKey;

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
                ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
                    if types.contains(&$security_type) {
                        Ok(Some(Box::new(<$security>::new(auth_identity.try_into()?))))
                    } else {
                        Ok(None)
                    }
                }

                fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
                    Box::new(Self)
                }
            }
        };
    }

    #[derive(Debug)]
    pub struct NoSecuritySelector;

    impl SecuritySelector for NoSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::NONE) {
                Ok(Some(Box::new(NoSecurityHandshake::new(auth_identity))))
            } else {
                Ok(None)
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }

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
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::ULTRA) {
                Ok(Some(Box::new(UltraSecurityHandshake::new(
                    auth_identity.try_into()?,
                    self.boxed_clone(),
                    version,
                ))))
            } else if types.contains(&SecurityType::VNC_AUTHENTICATION) {
                Ok(Some(Box::new(VncAuthenticationHandshake::new(
                    auth_identity.try_into()?,
                ))))
            } else {
                Ok(None)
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
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::ULTRA) {
                Ok(Some(Box::new(UltraSecurityHandshake::new(
                    auth_identity.try_into()?,
                    self.boxed_clone(),
                    version,
                ))))
            } else if types.contains(&SecurityType::MSLOGONII_AUTHENTICATION) {
                Ok(Some(Box::new(MsLogon2SecurityHandshake::new(
                    auth_identity.try_into()?,
                ))))
            } else {
                Ok(None)
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }

    #[derive(Debug)]
    pub struct RsaAesSecuritySelector {
        pub(crate) client_key: RsaPrivateKey,
    }

    impl SecuritySelector for RsaAesSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::RSA_AES_UNENCRYPTED) {
                Ok(Some(Box::new(RsaAesNeSecurityHandshake::new_with_client_key(
                    auth_identity.try_into()?,
                    self.client_key.clone(),
                )?)))
            } else if types.contains(&SecurityType::RSA_AES) {
                Ok(Some(Box::new(RsaAesSecurityHandshake::new(auth_identity.try_into()?)?)))
            } else {
                Ok(None)
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self {
                client_key: self.client_key.clone(),
            })
        }
    }

    create_security_selector!(
        VeNCryptSecuritySelector,
        VeNCryptSecurityHandshake,
        SecurityType::VENCRYPT
    );

    create_security_selector!(TightSecuritySelector, TightSecurityHandshake, SecurityType::TIGHT);
}

use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, PublicKeyExchange, RsaAesMessage};
use irontightvnc_pdu::{
    OwnedTightServerInit, SecuritySubtypeList, TightClientMessage, TightEncoding, TightSecuritySubtype,
    TightServerInit, TightServerMessage, TunnelList,
};
use ironultravnc_pdu::UltraAuthRepeat;
use ironvnc_idrac_pdu::AccessMode;
use ironvnc_idrac_pdu::server_messages::{IDracServerMessage, KeyboardLedStatus};
use ironvnc_stream_filter::IdracFilter;
use ironvnc_testsuite_extra::mock::MockStream;
use ironvnc_tokio::{FilteredStream, LocalTokioFramed};
use security_selectors::*;

fn rfc6143_server_init() -> Rfc6143OwnedServerInit {
    Rfc6143ServerInit {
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

fn tight_server_init() -> OwnedTightServerInit {
    TightServerInit {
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
        name: VncStr::from_static(b"name"),
        server_messages: vec![
            TightServerMessage::FILE_LIST_DATA,
            TightServerMessage::FILE_DOWNLOAD_DATA,
            TightServerMessage::FILE_UPLOAD_CANCEL,
            TightServerMessage::FILE_DOWNLOAD_FAILED,
        ],
        client_messages: vec![
            TightClientMessage::FILE_LIST_REQUEST,
            TightClientMessage::FILE_DOWNLOAD_REQUEST,
            TightClientMessage::FILE_UPLOAD_REQUEST,
            TightClientMessage::FILE_UPLOAD_DATA,
            TightClientMessage::FILE_DOWNLOAD_CANCEL,
            TightClientMessage::FILE_UPLOAD_FAILED,
        ],
        encodings: vec![
            TightEncoding::COPYRECT,
            TightEncoding::RRE,
            TightEncoding::CORRE,
            TightEncoding::HEXTILE,
            TightEncoding::ZLIB,
            TightEncoding::ZLIBHEX,
            TightEncoding::TIGHT,
            TightEncoding::COMPRESSION_LEVEL,
            TightEncoding::JPEG_QUALITY_LEVEL,
            TightEncoding::X_CURSOR,
            TightEncoding::CURSOR,
            TightEncoding::POINTER_POSITION,
            TightEncoding::LASTRECT,
            TightEncoding::DESKTOP_SIZE,
        ],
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
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(Default::default(), Box::new(NoSecuritySelector)),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::NONE,
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(Default::default(), Box::new(NoSecuritySelector)),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::NONE,
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_real_authentication_case() -> TestCase {
    let n = BigUint::new(vec![
        1096747835, 1333756510, 1116039644, 3709263624, 3440849682, 1554890988, 1722519199, 3114929843, 256759221,
        645567894, 1919517351, 2257589955, 4041923416, 2063358026, 3820372635, 454414846, 3323465807, 3429138836,
        4118508424, 2777595722, 941106664, 3880496507, 2616676931, 2190471745, 1109951096, 2428233093, 3861627626,
        783883385, 4155662979, 2376192220, 2797438947, 2817986456, 3700076705, 2151279630, 3834852626, 1533642671,
        605592448, 1515349868, 2734557975, 3526003590, 1471925286, 283279442, 1873406236, 1466447573, 1290051545,
        2070096249, 3264843004, 3131539487, 1104469021, 1412262764, 3361137736, 268856248, 4083132009, 4013394721,
        2219795723, 385814255, 3253043743, 900245955, 2114802281, 2768755466, 3492425711, 2971731106, 1308536974,
        3210710794,
    ]);
    let e = BigUint::new(vec![65537]);
    let d = BigUint::new(vec![
        368742577, 2825376809, 2840126507, 1883571158, 1793147079, 1785741532, 1022540525, 2867196385, 1769036148,
        3486263761, 3363770768, 68471813, 1811331166, 1817187415, 2663852077, 2764749858, 2243991573, 311783215,
        2566055086, 728124408, 2288049328, 2374062069, 2991776633, 1824979746, 1236240641, 2521934179, 2942482482,
        3665260266, 2312288114, 3275967009, 3179013205, 2972681329, 4197202893, 661126485, 325369335, 4111725573,
        773249044, 756759051, 1685811356, 2071710082, 4048342162, 1674826065, 3418327379, 2605889997, 2573661983,
        1990159534, 2970022474, 2645440763, 1260170954, 133731471, 11563125, 2750135906, 3612119898, 3535542031,
        367087052, 849149729, 2661107320, 450288762, 4113806154, 2853007215, 1105756226, 2547180399, 1817927418,
        2973497286,
    ]);
    let primes = vec![
        BigUint::new(vec![
            2944501097, 3875678928, 3387620006, 1721225896, 3957904844, 4126388698, 1427513487, 1243457210, 3867158926,
            1753583723, 868044948, 283019286, 232032930, 3717915681, 3242539350, 205856955, 159871953, 437985495,
            2184077688, 3114632029, 1437544135, 339092952, 313304535, 4161992025, 3015960928, 2270927272, 1370535765,
            3384682983, 3662557620, 3912021220, 3962365884, 3654392917,
        ]),
        BigUint::new(vec![
            2540716803, 553151058, 1780488820, 2660255230, 213031214, 1876270565, 1334164308, 2025551362, 917041315,
            2310481282, 1588150357, 3860633226, 1692718790, 2919676096, 3227290860, 1164418102, 1998824725, 2128798145,
            87337169, 698124314, 1174039460, 160492968, 891465309, 3118017317, 3805930612, 646190575, 2599755374,
            3197792855, 3106864513, 149390893, 2478267335, 3773512637,
        ]),
    ];

    let client_key = RsaPrivateKey::from_components(n, e, d, primes).expect("RSA private key");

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
                    111, 93, 241, 119, 8, 177, 215, 53, 215, 242, 54, 87, 160, 166, 113, 117, 150, 245, 36, 241, 236,
                    243, 114, 179, 199, 127, 244, 226, 110, 159, 11, 90, 182, 199, 212, 160,
                ]
                .as_slice()
                .into(),
            })
            .with(RsaAesMessage {
                encrypted_message: [
                    56, 207, 164, 131, 49, 117, 165, 80, 214, 250, 64, 238, 0, 138, 138, 246, 241,
                ]
                .as_slice()
                .into(),
            })
            .with(SecurityResultV38::Ok)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                // Here we use the seeded random generator, so the generated values will be the same every time.
                rand: Some(Box::new(StdRng::seed_from_u64(123))),
            },
            Box::new(RsaAesSecuritySelector { client_key }),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::RSA_AES_UNENCRYPTED,
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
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
            .with(rfc6143_server_init()),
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
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_none_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::NONE],
            })
            .with(SecurityResultV38::Ok)
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vnc_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VNC_AUTHENTICATION],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Ok)
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_unix_login_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::UNIX_LOGIN_AUTHENTICATION],
            })
            .with(SecurityResultV38::Ok)
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_none_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_vnc_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_plain_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_x509_none_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_x509_vnc_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_tight_vencrypt_x509_plain_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VENCRYPT],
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
            .with(tight_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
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
#[case::v38_tight_none_security(v38_tight_none_security_case())]
#[case::v38_tight_vnc_security(v38_tight_vnc_security_case())]
#[case::v38_tight_unix_login_security(v38_tight_unix_login_security_case())]
#[case::v38_tight_vencrypt_none_security(v38_tight_vencrypt_none_security_case())]
#[case::v38_tight_vencrypt_vnc_security(v38_tight_vencrypt_vnc_security_case())]
#[case::v38_tight_vencrypt_plain_security(v38_tight_vencrypt_plain_security_case())]
#[case::v38_tight_vencrypt_x509_none_security(v38_tight_vencrypt_x509_none_security_case())]
#[case::v38_tight_vencrypt_x509_vnc_security(v38_tight_vencrypt_x509_vnc_security_case())]
#[case::v38_tight_vencrypt_x509_plain_security(v38_tight_vencrypt_x509_plain_security_case())]
#[tokio::test]
async fn connect(#[case] test_case: TestCase) {
    let TestCase {
        stream,
        mut connector,
        result: expected_result,
        ..
    } = test_case;

    let mut framed = LocalTokioFramed::new(stream);

    let mut result = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .expect("connection result");

    loop {
        match result {
            ConnectionState::Connected(result) => {
                // Don't compare AuthenticatedData since It's computed using random data and so is different every run.
                assert_eq!(result.version, expected_result.version, "Version mismatch");
                assert_eq!(result.security, expected_result.security, "SecurityType mismatch");

                assert_eq!(
                    result.server_init.framebuffer_width(),
                    expected_result.server_init.framebuffer_width(),
                    "ServerInit framebuffer width mismatch"
                );
                assert_eq!(
                    result.server_init.framebuffer_height(),
                    expected_result.server_init.framebuffer_height(),
                    "ServerInit framebuffer height mismatch"
                );
                assert_eq!(
                    result.server_init.pixel_format(),
                    expected_result.server_init.pixel_format(),
                    "ServerInit pixel format mismatch"
                );
                assert_eq!(
                    result.server_init.name(),
                    expected_result.server_init.name(),
                    "ServerInit name mismatch"
                );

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

#[tokio::test]
async fn connect_to_idrac() {
    let expected_server_init = rfc6143_server_init();
    let mut filtered_stream = FilteredStream::new(
        MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::NONE],
            })
            // iDRAC message that must be filtered out.
            .with(IDracServerMessage::KeyboardLedStatus(KeyboardLedStatus {
                led_status: 1,
            }))
            .with(SecurityResultV38::Ok)
            .with(expected_server_init.clone()),
    );
    filtered_stream.insert_filter(Box::new(IdracFilter::new([0; 24], true, AccessMode::FULL_ACCESS)));

    let mut client_connector = ClientConnector::new(Default::default(), Box::new(NoSecuritySelector));

    let mut framed = LocalTokioFramed::new(filtered_stream);

    let result = ironvnc_async::connector::connect(&mut framed, &mut client_connector)
        .await
        .expect("connection result");

    match result {
        ConnectionState::Connected(result) => {
            assert_eq!(result.version, ProtocolVersion::V3_8, "Version mismatch");
            assert_eq!(result.security, SecurityType::NONE, "SecurityType mismatch");

            assert_eq!(
                result.server_init.framebuffer_width(),
                expected_server_init.framebuffer_width(),
                "ServerInit framebuffer width mismatch"
            );
            assert_eq!(
                result.server_init.framebuffer_height(),
                expected_server_init.framebuffer_height(),
                "ServerInit framebuffer height mismatch"
            );
            assert_eq!(
                result.server_init.pixel_format(),
                expected_server_init.pixel_format(),
                "ServerInit pixel format mismatch"
            );
            assert_eq!(
                result.server_init.name(),
                expected_server_init.name(),
                "ServerInit name mismatch"
            );
        }
        _ => panic!("connection result must be connected"),
    }
}

struct FailureTestCase {
    stream: MockStream,
    connector: ClientConnector,
    result: ConnectorError,
}

fn v33_failed_case() -> FailureTestCase {
    FailureTestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_3)
            .with(SecurityChoiceV33::Success {
                security_type: SecurityType::VNC_AUTHENTICATION,
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV33::Failed)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(VncAuthenticationSecuritySelector),
        ),
        result: ConnectorError::logon_failure("security handshake failed"),
    }
}

fn v33_failed_too_many_attempts_case() -> FailureTestCase {
    FailureTestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_3)
            .with(SecurityChoiceV33::Success {
                security_type: SecurityType::VNC_AUTHENTICATION,
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV33::FailedTooManyAttempts)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(VncAuthenticationSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed because of too many attempts",
            ConnectorErrorKind::LogonFailure(None),
        ),
    }
}

fn v38_failed_ultra_case() -> FailureTestCase {
    let reason: VncString = "authentication rejected".into();
    FailureTestCase {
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
            .with(SecurityResultV38::Failed { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(UltraSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_too_many_attempts_ultra_case() -> FailureTestCase {
    let reason: VncString = "authentication rejected".into();
    FailureTestCase {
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
            .with(SecurityResultV38::FailedTooManyAttempts { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: None,
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(UltraSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed because of too many attempts",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_tight_case() -> FailureTestCase {
    let reason: VncString = "Authentication failed".into();
    FailureTestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VNC_AUTHENTICATION],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::Failed { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_too_many_attempts_tight_case() -> FailureTestCase {
    let reason: VncString = "Authentication failed".into();
    FailureTestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::TIGHT],
            })
            .with(TunnelList { tunnels: vec![] })
            .with(SecuritySubtypeList {
                security_subtypes: vec![TightSecuritySubtype::VNC_AUTHENTICATION],
            })
            .with(VncAuthenticationChallenge { challenge: [1; 16] })
            .with(SecurityResultV38::FailedTooManyAttempts { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: None,
            },
            Box::new(TightSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed because of too many attempts",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_tiger_case() -> FailureTestCase {
    let reason: VncString = "Authentication failed".into();
    FailureTestCase {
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
            .with(SecurityResultV38::Failed { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_too_many_attempts_tiger_case() -> FailureTestCase {
    let reason: VncString = "Authentication failed".into();
    FailureTestCase {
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
            .with(SecurityResultV38::FailedTooManyAttempts { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed because of too many attempts",
            ConnectorErrorKind::WrongPassword(Some(reason)),
        ),
    }
}

fn v38_failed_unknown_case() -> FailureTestCase {
    let reason: VncString = "Some unknown message".into();
    FailureTestCase {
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
            .with(SecurityResultV38::Failed { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed",
            ConnectorErrorKind::LogonFailure(Some(reason)),
        ),
    }
}

fn v38_failed_too_many_attempts_unknown_case() -> FailureTestCase {
    let reason: VncString = "Some unknown message".into();
    FailureTestCase {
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
            .with(SecurityResultV38::FailedTooManyAttempts { reason: reason.clone() })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(Box::<OsRng>::default()),
            },
            Box::new(VeNCryptSecuritySelector),
        ),
        result: ConnectorError::new(
            "security handshake failed because of too many attempts",
            ConnectorErrorKind::LogonFailure(Some(reason)),
        ),
    }
}

#[rstest]
#[timeout(Duration::from_millis(100))]
#[case::v33_failed(v33_failed_case())]
#[case::v33_failed_too_many_attempts(v33_failed_too_many_attempts_case())]
#[case::v38_failed_ultra(v38_failed_ultra_case())]
#[case::v38_failed_too_many_attempts_ultra(v38_failed_too_many_attempts_ultra_case())]
#[case::v38_failed_tiger(v38_failed_tiger_case())]
#[case::v38_failed_too_many_attempts_tiger(v38_failed_too_many_attempts_tiger_case())]
#[case::v38_failed_tight(v38_failed_tight_case())]
#[case::v38_failed_too_many_attempts_tight(v38_failed_too_many_attempts_tight_case())]
#[case::v38_failed_unknown(v38_failed_unknown_case())]
#[case::v38_failed_too_many_attempts_unknown(v38_failed_too_many_attempts_unknown_case())]
#[tokio::test]
async fn connection_failed(#[case] test_case: FailureTestCase) {
    let FailureTestCase {
        stream,
        mut connector,
        result: expected_result,
        ..
    } = test_case;

    let mut framed = LocalTokioFramed::new(stream);

    match ironvnc_async::connector::connect(&mut framed, &mut connector).await {
        Ok(_) => unreachable!("connect must end with error"),
        Err(err) => {
            assert_eq!(format!("{}", err), format!("{}", expected_result))
        }
    }
}

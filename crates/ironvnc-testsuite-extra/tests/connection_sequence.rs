use core::time::Duration;

use expect_test::{Expect, expect};
use ironard_impl::ArdServerInitDecoder;
use ironard_pdu::{
    ARD_SESSION_SELECT_INFO, ArdClientInit, ArdClientInitFlags, ArdSessionSelect, ArdSessionSelectInfo,
    ArdSessionSelectResponse, ArdSessionTarget as PduArdSessionTarget, OwnedArdServerInit,
};
use ironultravnc_impl::{DsmChallengeResult, DsmPlugin, DsmResponse, DsmRuntime};
use ironultravnc_pdu::mslogon2::MsLogon2DhChallenge;
use ironvencrypt_pdu::{
    VeNCryptAcknowledgment, VeNCryptProtocolVersion, VeNCryptSecuritySubtype, VeNCryptSecuritySubtypeList,
};
use ironvnc_async::connector::{ConnectionResult, ConnectionState};
use ironvnc_cfg::{
    ArdSessionSelectingClientInitCreator, ArdSessionSelection, ArdSessionTarget, DsmSecuritySelector,
    IronSecurityResultDecoderProvider, IronSecuritySelector,
};
use ironvnc_connector::{
    ClientConnector, ClientInitCreator, ConnectorResult, GenericAuthIdentity, SecurityHandshake as _,
    SecuritySelector as _, Sequence as _, ServerInitDecoder, ServerInitDecoderProvider,
};
use ironvnc_core::{BitsPerPixel, Decode as _, PixelFormat, Secret, SecurityType, VncStr, VncString};
use ironvnc_rfc6143_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityListV37, SecurityResultV33, SecurityResultV38,
};
use ironvnc_rfc6143_pdu::initialisation::{
    ClientInit, Rfc6143ClientInit, Rfc6143OwnedServerInit, Rfc6143ServerInit, ServerInit as _,
};
use ironvnc_rfc6143_pdu::security::{DhChallenge, VncAuthenticationChallenge};
use rand::SeedableRng as _;
use rand::rngs::ChaCha20Rng;
use rsa::{BoxedUint, RsaPrivateKey};
use rstest::rstest;

mod security_selectors {
    use ironrealvnc_impl::{RsaAesNeSecurityHandshake, RsaAesSecurityHandshake};
    use irontightvnc_impl::TightSecurityHandshake;
    use ironultravnc_impl::{
        DsmPluginSecurityHandshake, DsmRuntime, MsLogon2SecurityHandshake, UltraSecurityHandshake,
    };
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
            pub(super) struct $name;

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
    pub(super) struct NoSecuritySelector;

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
    pub(super) struct UltraSecuritySelector;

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
    pub(super) struct MsLogon2SecuritySelector;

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
    pub(super) struct RsaAesSecuritySelector {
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

    #[derive(Debug)]
    pub(super) struct DsmPluginSecuritySelector;

    impl SecuritySelector for DsmPluginSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _version: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::DSM_PLUGIN) {
                Ok(Some(Box::new(DsmPluginSecurityHandshake::new())))
            } else if types.contains(&SecurityType::DSM_PLUGIN_OLD) {
                Ok(Some(Box::new(DsmPluginSecurityHandshake::new_for(
                    SecurityType::DSM_PLUGIN_OLD,
                ))))
            } else if types.contains(&SecurityType::VNC_AUTHENTICATION) {
                // Stand-in for a continuation auth re-negotiated after the DSM plugin handshake.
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
    pub(super) struct DsmRuntimeSecuritySelector;

    impl SecuritySelector for DsmRuntimeSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _version: ProtocolVersion,
            auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::DSM_PLUGIN) {
                Ok(Some(Box::new(DsmRuntime::new(
                    super::TestDsmPlugin::default(),
                    auth_identity.password.take(),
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
    pub(super) struct DsmLegacyRuntimeSecuritySelector;

    impl SecuritySelector for DsmLegacyRuntimeSecuritySelector {
        fn select_security(
            &self,
            types: &[SecurityType],
            _version: ProtocolVersion,
            _auth_identity: &mut GenericAuthIdentity,
        ) -> ConnectorResult<Option<Box<dyn SecurityHandshake<SecurityType>>>> {
            if types.contains(&SecurityType::DSM_PLUGIN_OLD) {
                Ok(Some(Box::new(DsmRuntime::new_for(
                    super::TestDsmPlugin::default(),
                    None,
                    SecurityType::DSM_PLUGIN_OLD,
                ))))
            } else {
                Ok(None)
            }
        }

        fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
            Box::new(Self)
        }
    }
}

use ironrealvnc_pdu::rsa_aes::{ChallengeExchange, PublicKeyExchange, RsaAesMessage};
use irontightvnc_impl::TightServerInitDecoder;
use irontightvnc_pdu::{
    OwnedTightServerInit, SecuritySubtypeList, TightClientMessage, TightEncoding, TightSecuritySubtype,
    TightServerInit, TightServerMessage, TunnelList,
};
use ironultravnc_pdu::UltraAuthRepeat;
use ironvnc_idrac_pdu::AccessMode;
use ironvnc_idrac_pdu::server_messages::{IDracServerMessage, KeyboardLedStatus};
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use ironvnc_stream_filter::IdracFilter;
use ironvnc_testsuite_extra::make_rand;
use ironvnc_testsuite_extra::mock::MockStream;
use ironvnc_tokio::{FilteredStream, LocalTokioFramed};
use security_selectors::*;

#[derive(Debug)]
struct Rfc6143ClientInitCreator;

impl ClientInitCreator for Rfc6143ClientInitCreator {
    fn create(&self, _: ProtocolVersion) -> Box<dyn ClientInit> {
        Box::new(Rfc6143ClientInit { shared_flag: true })
    }
}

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

#[derive(Debug)]
struct Rfc6143ServerInitDecoderProvider;

impl ServerInitDecoderProvider for Rfc6143ServerInitDecoderProvider {
    fn create(&self, _: ProtocolVersion, _: SecurityType) -> Box<dyn ServerInitDecoder> {
        Box::new(Rfc6143ServerInitDecoder)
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

#[derive(Debug)]
struct TightServerInitDecoderProvider;

impl ServerInitDecoderProvider for TightServerInitDecoderProvider {
    fn create(&self, _: ProtocolVersion, _: SecurityType) -> Box<dyn ServerInitDecoder> {
        Box::new(TightServerInitDecoder)
    }
}

#[derive(Debug)]
struct ArdClientInitCreator;

impl ClientInitCreator for ArdClientInitCreator {
    fn create(&self, _: ProtocolVersion) -> Box<dyn ClientInit> {
        Box::new(ArdClientInit {
            flags: ArdClientInitFlags::SHARED | ArdClientInitFlags::SELECT | ArdClientInitFlags::ENHANCED,
        })
    }
}

fn ard_server_init() -> OwnedArdServerInit {
    OwnedArdServerInit {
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
        reserved: 0,
        server_flags: 0,
        server_commands: [0, 1, 0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8],
        name: VncStr::from_static(b"ARD server"),
    }
}

#[derive(Debug)]
struct ArdServerInitDecoderProvider;

impl ServerInitDecoderProvider for ArdServerInitDecoderProvider {
    fn create(&self, _: ProtocolVersion, _: SecurityType) -> Box<dyn ServerInitDecoder> {
        Box::new(ArdServerInitDecoder)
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
        connector: ClientConnector::new(
            Default::default(),
            Box::new(NoSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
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
        connector: ClientConnector::new(
            Default::default(),
            Box::new(NoSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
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
                verify_server_key: false,
            },
            Box::new(VncAuthenticationSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(VncAuthenticationSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                    255u8, 255, 255, 255, 255, 255, 255, 255, 201, 15, 218, 162, 33, 104, 194, 52, 196, 198, 98, 139,
                    128, 220, 28, 209, 41, 2, 78, 8, 138, 103, 204, 116, 2, 11, 190, 166, 59, 19, 155, 34, 81, 74, 8,
                    121, 142, 52, 4, 221, 239, 149, 25, 179, 205, 58, 67, 27, 48, 43, 10, 109, 242, 95, 20, 55, 79,
                    225, 53, 109, 109, 81, 194, 69, 228, 133, 181, 118, 98, 94, 126, 198, 244, 76, 66, 233, 166, 55,
                    237, 107, 11, 255, 92, 182, 244, 6, 183, 237, 238, 56, 107, 251, 90, 137, 159, 165, 174, 159, 36,
                    17, 124, 75, 31, 230, 73, 40, 102, 81, 236, 230, 83, 129, 255, 255, 255, 255, 255, 255, 255, 255,
                ]
                .as_slice()
                .into(),
                public_value: [
                    54u8, 239, 34, 212, 108, 235, 69, 97, 247, 154, 30, 181, 98, 137, 17, 63, 218, 44, 5, 93, 135, 179,
                    34, 223, 38, 220, 107, 50, 209, 9, 204, 37, 51, 103, 55, 112, 80, 111, 64, 224, 121, 53, 50, 144,
                    175, 181, 11, 189, 221, 248, 59, 206, 29, 207, 103, 204, 148, 117, 2, 56, 232, 151, 149, 237, 81,
                    119, 89, 162, 247, 54, 204, 181, 72, 116, 84, 137, 123, 101, 65, 26, 12, 175, 207, 131, 106, 84,
                    210, 29, 81, 129, 193, 14, 38, 238, 239, 221, 189, 33, 236, 50, 223, 10, 146, 158, 121, 62, 220,
                    20, 195, 108, 189, 200, 191, 92, 181, 6, 64, 142, 177, 211, 126, 183, 32, 116, 139, 13, 98, 209,
                ]
                .as_slice()
                .into(),
            })
            .with(SecurityResultV33::Ok)
            .with(ard_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: Some(Secret::new("password".into())),
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(DhSecuritySelector),
            Box::new(ArdClientInitCreator),
            Box::new(ArdServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V_ARD,
            security: SecurityType::DIFFIE_HELLMAN_AUTHENTICATION,
            server_init: Box::new(ard_server_init()),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(UltraSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(MsLogon2SecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
    rsa_aes_real_test_case(false)
}

fn rsa_aes_real_test_case(verify_server_key: bool) -> TestCase {
    let n = BoxedUint::from_be_slice_vartime(&[
        163, 82, 249, 41, 88, 212, 188, 212, 59, 11, 48, 9, 220, 181, 233, 58, 76, 40, 102, 77, 30, 19, 157, 246, 57,
        247, 17, 118, 22, 138, 30, 180, 128, 34, 14, 116, 15, 140, 114, 204, 39, 135, 119, 11, 7, 21, 176, 246, 221,
        112, 215, 152, 216, 151, 59, 60, 226, 115, 154, 188, 222, 236, 116, 111, 178, 154, 105, 135, 103, 204, 112,
        125, 71, 197, 159, 133, 110, 215, 113, 96, 62, 143, 36, 6, 63, 226, 243, 174, 243, 57, 208, 247, 144, 142, 79,
        183, 19, 111, 191, 44, 146, 134, 179, 123, 180, 149, 65, 135, 204, 216, 80, 58, 87, 204, 203, 204, 159, 202,
        179, 10, 246, 211, 164, 160, 237, 136, 222, 224, 209, 84, 168, 155, 203, 194, 24, 170, 235, 42, 190, 98, 1,
        148, 11, 113, 203, 174, 79, 2, 206, 208, 86, 206, 9, 52, 249, 159, 52, 228, 166, 103, 19, 117, 188, 252, 62,
        128, 155, 232, 92, 207, 133, 245, 71, 116, 45, 116, 10, 111, 109, 134, 47, 115, 13, 26, 126, 61, 12, 24, 85,
        140, 73, 151, 222, 197, 69, 12, 169, 44, 231, 178, 243, 119, 71, 12, 30, 246, 212, 248, 240, 16, 110, 174, 75,
        91, 231, 108, 60, 152, 248, 31, 193, 222, 58, 99, 13, 1, 130, 182, 21, 235, 26, 145, 61, 79, 117, 99, 242, 74,
        235, 59, 79, 13, 118, 127, 39, 248, 57, 231, 242, 44, 64, 158, 234, 228, 48, 139,
    ]);
    let e = BoxedUint::from_be_slice_vartime(&[0, 0, 0, 0, 0, 1, 0, 1]);
    let d = BoxedUint::from_be_slice_vartime(&[
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 90, 224, 102, 71, 125, 104, 18, 17, 189, 48, 194, 112, 26,
        97, 21, 255, 28, 53, 54, 135, 30, 127, 39, 219, 195, 241, 23, 196, 47, 82, 119, 55, 84, 60, 158, 242, 49, 92,
        162, 219, 185, 251, 4, 96, 28, 119, 19, 90, 169, 104, 138, 110, 63, 198, 22, 110, 16, 74, 231, 4, 196, 189,
        169, 36, 37, 171, 9, 161, 16, 62, 143, 49, 6, 104, 142, 20, 126, 210, 94, 1, 129, 141, 192, 43, 194, 12, 148,
        46, 250, 163, 103, 4, 249, 104, 86, 46, 182, 31, 237, 173, 237, 114, 10, 24, 129, 40, 179, 167, 206, 113, 102,
        98, 176, 76, 1, 242, 63, 207, 87, 196, 120, 6, 215, 137, 187, 225, 246, 177, 25, 215, 113, 239, 136, 28, 3,
        237, 80, 220, 88, 61, 181, 248, 225, 224, 106, 204, 146, 224, 137, 240, 158, 65, 23, 186, 144, 65, 203, 194,
        61, 122, 194, 237, 102, 170, 73, 124, 221, 184, 237, 158, 191, 4, 211, 196, 142, 15, 56, 151, 99, 200, 53, 77,
        210, 249, 21, 64, 53, 224, 36, 241, 200, 175, 147, 78, 102, 96, 123, 103, 59, 94, 176, 73, 133, 91, 123, 104,
        102, 45, 35, 192, 7, 114, 58, 9, 76, 121, 237, 124, 41, 46, 168, 189, 157, 166, 132, 32, 147, 238, 238, 172,
        22, 34, 139, 233, 235, 105, 31, 33, 200, 27, 40, 2, 56, 81, 60, 174, 93, 68, 208, 115, 145, 70, 76, 155, 244,
        81,
    ]);
    let primes = vec![
        BoxedUint::from_be_slice_vartime(&[
            211, 202, 18, 9, 84, 82, 91, 33, 53, 180, 132, 168, 206, 114, 188, 25, 85, 159, 97, 216, 17, 99, 158, 74,
            71, 155, 229, 76, 110, 65, 8, 200, 108, 181, 122, 70, 39, 121, 89, 22, 252, 42, 93, 206, 246, 65, 42, 205,
            201, 85, 150, 65, 70, 175, 162, 105, 132, 158, 16, 161, 208, 73, 50, 70, 233, 80, 138, 49, 193, 36, 189,
            220, 69, 192, 119, 78, 123, 113, 9, 155, 110, 111, 93, 59, 161, 42, 100, 177, 98, 223, 31, 199, 237, 137,
            156, 239, 75, 43, 207, 91, 239, 208, 101, 212, 6, 237, 228, 19, 232, 216, 241, 247, 73, 191, 83, 75, 66,
            178, 249, 249, 250, 33, 233, 190, 202, 244, 219, 253,
        ]),
        BoxedUint::from_be_slice_vartime(&[
            197, 106, 241, 71, 226, 26, 235, 238, 174, 178, 90, 101, 46, 21, 222, 54, 90, 35, 141, 221, 206, 114, 154,
            52, 12, 111, 165, 99, 19, 170, 56, 86, 184, 26, 153, 145, 95, 127, 72, 215, 186, 122, 120, 36, 41, 217, 31,
            218, 237, 250, 30, 239, 65, 52, 62, 124, 75, 44, 78, 73, 6, 14, 77, 46, 21, 19, 70, 245, 117, 93, 134, 43,
            88, 85, 30, 207, 72, 66, 167, 223, 201, 216, 93, 125, 68, 221, 218, 153, 193, 226, 117, 161, 253, 227, 110,
            153, 34, 108, 241, 181, 151, 24, 76, 167, 17, 252, 36, 219, 80, 138, 50, 232, 200, 239, 128, 158, 41, 51,
            125, 38, 220, 229, 192, 117, 247, 44, 113, 39,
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
                    166, 81, 94, 43, 138, 230, 185, 22, 48, 214, 21, 176, 226, 11, 238, 75, 236, 110, 23, 2, 222, 68,
                    37, 173, 240, 91, 141, 183, 22, 167, 10, 57, 93, 66, 166, 236, 205, 124, 211, 40, 254, 99, 59, 206,
                    230, 39, 212, 218, 170, 64, 30, 73, 155, 159, 111, 161, 234, 161, 15, 204, 239, 57, 55, 212, 165,
                    225, 124, 34, 70, 135, 98, 24, 77, 75, 230, 93, 86, 105, 62, 233, 110, 149, 33, 156, 240, 196, 133,
                    169, 83, 227, 94, 177, 186, 124, 250, 206, 40, 126, 10, 249, 32, 213, 36, 63, 88, 44, 36, 233, 159,
                    181, 214, 31, 54, 209, 0, 255, 47, 44, 139, 163, 27, 212, 159, 127, 243, 100, 133, 173, 230, 18,
                    78, 84, 126, 37, 69, 5, 106, 217, 233, 176, 67, 73, 14, 50, 41, 65, 126, 214, 78, 38, 4, 124, 147,
                    16, 132, 205, 122, 241, 79, 13, 214, 207, 223, 209, 8, 25, 85, 255, 0, 1, 132, 107, 124, 228, 26,
                    23, 164, 220, 108, 125, 133, 200, 239, 148, 100, 0, 62, 115, 31, 5, 168, 149, 102, 255, 210, 165,
                    7, 16, 143, 43, 181, 82, 205, 103, 135, 146, 123, 39, 70, 103, 11, 19, 208, 217, 169, 120, 54, 144,
                    147, 98, 6, 151, 242, 121, 8, 90, 183, 226, 69, 137, 157, 62, 150, 32, 187, 106, 145, 254, 82, 251,
                    172, 115, 33, 174, 98, 47, 31, 133, 228, 132, 232, 79, 55, 191, 36, 45,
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
                    37, 132, 118, 53, 86, 254, 92, 30, 73, 253, 144, 216, 203, 214, 80, 123, 118, 52, 200, 64, 46, 236,
                    89, 202, 39, 190, 196, 105, 206, 61, 10, 215, 154, 90, 108, 45, 26, 151, 31, 248, 63, 95, 133, 176,
                    182, 216, 233, 97, 89, 197, 249, 68, 68, 192, 160, 245, 49, 201, 145, 244, 198, 26, 29, 53, 101,
                    193, 45, 112, 250, 25, 170, 153, 243, 70, 242, 149, 191, 166, 180, 110, 72, 99, 141, 101, 38, 53,
                    187, 16, 211, 204, 107, 168, 124, 44, 35, 161, 6, 44, 14, 129, 111, 11, 15, 146, 213, 44, 147, 205,
                    83, 87, 168, 255, 180, 99, 160, 233, 40, 45, 32, 251, 244, 5, 35, 51, 215, 30, 5, 16, 94, 152, 95,
                    79, 196, 153, 234, 221, 11, 214, 18, 53, 98, 89, 252, 196, 220, 242, 174, 10, 7, 153, 151, 143, 25,
                    226, 100, 30, 184, 41, 59, 11, 136, 41, 127, 1, 51, 83, 232, 45, 195, 40, 93, 43, 52, 102, 217,
                    160, 158, 148, 150, 67, 228, 255, 167, 87, 249, 243, 76, 141, 214, 151, 94, 176, 101, 88, 26, 100,
                    87, 87, 90, 78, 23, 99, 108, 150, 237, 227, 103, 219, 68, 236, 173, 239, 177, 57, 155, 44, 108,
                    215, 62, 156, 122, 14, 87, 108, 251, 134, 94, 225, 14, 206, 46, 123, 138, 52, 169, 114, 207, 221,
                    27, 107, 13, 214, 140, 67, 39, 241, 63, 39, 243, 177, 95, 200, 93, 133, 82, 85,
                ]
                .as_slice()
                .into(),
            })
            .with(RsaAesMessage {
                encrypted_message: [
                    136, 10, 224, 100, 21, 151, 87, 206, 137, 61, 27, 135, 123, 39, 109, 102, 97, 95, 41, 133, 72, 40,
                    162, 174, 101, 119, 26, 141, 45, 80, 48, 160, 153, 133, 82, 81,
                ]
                .as_slice()
                .into(),
            })
            .with(RsaAesMessage {
                encrypted_message: [
                    180, 94, 212, 222, 28, 180, 195, 123, 11, 95, 92, 186, 231, 108, 112, 47, 99,
                ]
                .as_slice()
                .into(),
            })
            .with(SecurityResultV38::Ok)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("test".into()),
                password: Some(Secret::new("password".into())),
                // Here we use the seeded random generator, so the generated values will be the same every time.
                rand: Some(Box::new(ChaCha20Rng::seed_from_u64(123))),
                verify_server_key,
            },
            Box::new(RsaAesSecuritySelector { client_key }),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_ident_security_case() -> TestCase {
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
                security_subtypes: vec![VeNCryptSecuritySubtype::Ident],
            })
            .with(SecurityResultV38::Ok)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: None,
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

// Regression: when the server advertises VeNCrypt and the negotiated subtype is X509Vnc
// (password-only VNC auth over TLS), the connector must not require a username.
fn v38_vencrypt_x509_vnc_password_only_security_case() -> TestCase {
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
                username: None,
                password: Some(Secret::new("password".into())),
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VENCRYPT,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

fn v38_vencrypt_x509_ident_security_case() -> TestCase {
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
                security_subtypes: vec![VeNCryptSecuritySubtype::X509Ident],
            })
            .with(VeNCryptAcknowledgment { ack: 1 })
            .with(SecurityResultV38::Ok)
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            GenericAuthIdentity {
                username: Some("username".into()),
                password: None,
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

// Regression: when the server advertises TIGHT and the negotiated sub-auth is
// VNC_AUTHENTICATION (password-only), the connector must not require a username.
fn v38_tight_vnc_security_password_only_case() -> TestCase {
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
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

// Regression: Tight -> VeNCrypt -> X509Vnc is password-only VNC auth over TLS, so the
// Tight -> VeNCrypt credential bridge must not require a username either.
fn v38_tight_vencrypt_x509_vnc_password_only_security_case() -> TestCase {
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
                username: None,
                password: Some(Secret::new("password".into())),
                rand: None,
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(TightServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::TIGHT,
            server_init: Box::new(tight_server_init()),
            authenticated_data: None,
        },
    }
}

// UltraVNC DSM plugin (security type 115). The plugin auth + cipher are client-side, so from the
// connector's view: select 115, park in TransportUpgrade (the harness marks it upgraded, standing in
// for the client running the plugin handshake and switching on the cipher), then read the DSM
// 4-byte status (0x00000000 = OK) and ServerInit over the — here plaintext, in a real session
// ciphered — transport.
fn v38_dsm_plugin_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::DSM_PLUGIN],
            })
            // DSM status word: 0x00000000 = authenticated.
            .with_bytes(&[0x00, 0x00, 0x00, 0x00])
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            Default::default(),
            Box::new(DsmPluginSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::DSM_PLUGIN,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

// DSM plugin followed by a "continue" (0xFFFFFFFF) status: the plugin auth succeeds, then the server
// layers a further authentication over the ciphered transport (e.g. MS-Logon). Modelled with VNC
// authentication as the re-negotiated inner type — the point is the connector re-entering
// security negotiation after the DSM upgrade and reading the inner auth's SecurityResult.
fn v38_dsm_plugin_continue_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::DSM_PLUGIN],
            })
            // Post-cipher DSM status word: 0xFFFFFFFF = continue.
            .with_bytes(&[0xFF, 0xFF, 0xFF, 0xFF])
            // Re-negotiated security-type list + inner auth over the (here plaintext) upgraded
            // transport — VNC authentication stands in for the layered auth (e.g. MS-Logon).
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
                rand: None,
                verify_server_key: false,
            },
            Box::new(DsmPluginSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            // After Continue, the connector re-enters security negotiation and selects the inner
            // type (VNC_AUTHENTICATION). The final security type reflects the re-negotiated one.
            security: SecurityType::VNC_AUTHENTICATION,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

// FreeVNC's legacy DsmPluginOld path has no integrated challenge and does not read a
// SecurityResult. Once the plugin cipher is active, the next plaintext RFB message is ServerInit.
fn v38_dsm_plugin_old_security_case() -> TestCase {
    TestCase {
        stream: MockStream::new()
            .with(ProtocolVersion::V3_8)
            .with(SecurityListV37::Success {
                security_types: vec![SecurityType::DSM_PLUGIN_OLD],
            })
            .with(rfc6143_server_init()),
        connector: ClientConnector::new(
            Default::default(),
            Box::new(DsmLegacyRuntimeSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::DSM_PLUGIN_OLD,
            server_init: Box::new(rfc6143_server_init()),
            authenticated_data: None,
        },
    }
}

#[rstest]
#[timeout(Duration::from_millis(100))]
#[case::v38_no_security(v38_no_security_case())]
#[case::v38_dsm_plugin_security(v38_dsm_plugin_security_case())]
#[case::v38_dsm_plugin_continue_security(v38_dsm_plugin_continue_security_case())]
#[case::v38_dsm_plugin_old_security(v38_dsm_plugin_old_security_case())]
#[case::v33_no_security(v33_no_security_case())]
#[case::v38_vnc_authentication(v38_vnc_authentication_security_case())]
#[case::v33_vnc_authentication(v33_vnc_authentication_security_case())]
#[case::v38_ard_authentication(v3_889_dh_security_case())]
#[case::v38_ultra_authentication(v38_ultra_authentication())]
#[case::v38_mslogon_authentication(v38_mslogon2_security_case())]
#[case::v38_vencrypt_none_security(v38_vencrypt_none_security_case())]
#[case::v38_vencrypt_vnc_security(v38_vencrypt_vnc_security_case())]
#[case::v38_vencrypt_plain_security(v38_vencrypt_plain_security_case())]
#[case::v38_vencrypt_ident_security(v38_vencrypt_ident_security_case())]
#[case::v38_vencrypt_x509_none_security(v38_vencrypt_x509_none_security_case())]
#[case::v38_vencrypt_x509_vnc_security(v38_vencrypt_x509_vnc_security_case())]
#[case::v38_vencrypt_x509_vnc_password_only_security(v38_vencrypt_x509_vnc_password_only_security_case())]
#[case::v38_vencrypt_x509_plain_security(v38_vencrypt_x509_plain_security_case())]
#[case::v38_vencrypt_x509_ident_security(v38_vencrypt_x509_ident_security_case())]
#[case::v38_real_authentication(v38_real_authentication_case())]
#[case::v38_tight_none_security(v38_tight_none_security_case())]
#[case::v38_tight_vnc_security(v38_tight_vnc_security_case())]
#[case::v38_tight_vnc_security_password_only(v38_tight_vnc_security_password_only_case())]
#[case::v38_tight_unix_login_security(v38_tight_unix_login_security_case())]
#[case::v38_tight_vencrypt_none_security(v38_tight_vencrypt_none_security_case())]
#[case::v38_tight_vencrypt_vnc_security(v38_tight_vencrypt_vnc_security_case())]
#[case::v38_tight_vencrypt_plain_security(v38_tight_vencrypt_plain_security_case())]
#[case::v38_tight_vencrypt_x509_none_security(v38_tight_vencrypt_x509_none_security_case())]
#[case::v38_tight_vencrypt_x509_vnc_security(v38_tight_vencrypt_x509_vnc_security_case())]
#[case::v38_tight_vencrypt_x509_vnc_password_only_security(v38_tight_vencrypt_x509_vnc_password_only_security_case())]
#[case::v38_tight_vencrypt_x509_plain_security(v38_tight_vencrypt_x509_plain_security_case())]
#[tokio::test]
async fn connect(#[case] test_case: TestCase) {
    let TestCase {
        stream,
        mut connector,
        result: expected_result,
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

#[rstest]
#[case::console(ArdSessionTarget::Console, PduArdSessionTarget::Console)]
#[case::virtual_display(ArdSessionTarget::VirtualDisplay, PduArdSessionTarget::VirtualDisplay)]
#[tokio::test]
async fn ard_session_selection_completes_before_connection(
    #[case] target: ArdSessionTarget,
    #[case] expected_target: PduArdSessionTarget,
) {
    let server_init = {
        let mut server_init = ard_server_init();
        server_init.server_flags = ARD_SESSION_SELECT_INFO;
        server_init
    };
    let stream = MockStream::new()
        .with(ProtocolVersion::V_ARD)
        .with(SecurityListV37::Success {
            security_types: vec![SecurityType::NONE],
        })
        .with(SecurityResultV33::Ok)
        .with(server_init)
        .with(ArdSessionSelectInfo {
            data: [0x01, 0x02, 0x03].as_slice().into(),
        })
        .with(ArdSessionSelectResponse {
            status: 0,
            data: [0; 74],
        });
    let mut connector = ClientConnector::new(
        Default::default(),
        Box::new(NoSecuritySelector),
        Box::new(ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(
            target,
        ))),
        Box::new(ArdServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );
    let mut framed = LocalTokioFramed::new(stream);

    let result = ironvnc_async::connector::connect(&mut framed, &mut connector)
        .await
        .expect("ARD session selection connection result");
    assert!(matches!(result, ConnectionState::Connected(_)));

    let stream = framed.into_inner_no_leftover();
    let request = ArdSessionSelect::decode(&stream.written()[stream.written().len() - 74..])
        .expect("session-selection request must be sent after the capability record");
    assert_eq!(request.target, expected_target);
}

#[tokio::test]
async fn ard_session_selection_rejection_prevents_connection() {
    let server_init = {
        let mut server_init = ard_server_init();
        server_init.server_flags = ARD_SESSION_SELECT_INFO;
        server_init
    };
    let stream = MockStream::new()
        .with(ProtocolVersion::V_ARD)
        .with(SecurityListV37::Success {
            security_types: vec![SecurityType::NONE],
        })
        .with(SecurityResultV33::Ok)
        .with(server_init)
        .with(ArdSessionSelectInfo {
            data: [].as_slice().into(),
        })
        .with(ArdSessionSelectResponse {
            status: ArdSessionSelectResponse::FAILURE_STATUS,
            data: [0; 74],
        });
    let mut connector = ClientConnector::new(
        Default::default(),
        Box::new(NoSecuritySelector),
        Box::new(ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(
            ArdSessionTarget::Console,
        ))),
        Box::new(ArdServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );
    let mut framed = LocalTokioFramed::new(stream);

    assert!(
        ironvnc_async::connector::connect(&mut framed, &mut connector)
            .await
            .is_err(),
        "a rejected ARD session selection must not produce a connection"
    );

    let stream = framed.into_inner_no_leftover();
    let request = ArdSessionSelect::decode(&stream.written()[stream.written().len() - 74..])
        .expect("the request must be sent before the server rejects it");
    assert_eq!(request.target, PduArdSessionTarget::Console);
}

#[derive(Debug, Default)]
struct TestDsmPlugin {
    passwords: Vec<Option<Vec<u8>>>,
    challenge_calls: usize,
    handshake_complete: bool,
    expects_challenge: bool,
}

impl DsmPlugin for TestDsmPlugin {
    fn set_password(&mut self, password: Option<&[u8]>) -> ConnectorResult<()> {
        self.passwords.push(password.map(Vec::from));
        Ok(())
    }

    fn handle_challenge(&mut self, challenge: &[u8], sequence: usize) -> ConnectorResult<DsmChallengeResult> {
        assert_eq!(challenge, b"abc");
        assert_eq!(sequence, 0);

        self.challenge_calls += 1;
        Ok(if self.challenge_calls == 1 {
            DsmChallengeResult::PasswordRequired
        } else {
            DsmChallengeResult::PasswordAccepted
        })
    }

    fn response(&mut self, sequence: usize) -> ConnectorResult<DsmResponse> {
        assert_eq!(sequence, 0);
        Ok(DsmResponse {
            data: vec![0xFE, 0xED],
            expects_challenge: self.expects_challenge,
        })
    }

    fn set_handshake_complete(&mut self) -> ConnectorResult<()> {
        self.handshake_complete = true;
        Ok(())
    }

    fn transform(&mut self, cleartext: &[u8]) -> ConnectorResult<Vec<u8>> {
        Ok(cleartext.iter().map(|byte| byte ^ 0xFF).collect())
    }

    fn restored_input_length(&mut self, cleartext_len: usize) -> ConnectorResult<usize> {
        Ok(cleartext_len)
    }

    fn restore(&mut self, ciphertext: &[u8]) -> ConnectorResult<Vec<u8>> {
        Ok(ciphertext.iter().map(|byte| byte ^ 0xFF).collect())
    }
}

#[test]
fn dsm_runtime_runs_integrated_handshake_and_activates_cipher() {
    let mut runtime = DsmRuntime::new(TestDsmPlugin::default(), Some(Secret::new("password".to_owned())));
    let mut output = ironvnc_core::WriteBuf::new();

    runtime.mark_transport_as_upgraded();
    runtime
        .step(
            &[
                0x03, 0x00, // challenge length, little-endian
                b'a', b'b', b'c', 0x00, // challenge and passphrase-used
            ],
            &mut output,
        )
        .expect("DSM response should succeed");
    assert_eq!(output.filled(), [0x02, 0x00, 0xFE, 0xED]);

    output.clear();
    runtime
        .step(&[], &mut output)
        .expect("DSM cipher activation should succeed");

    assert_eq!(
        runtime.plugin().passwords,
        vec![None, Some(b"password".to_vec())],
        "the runtime must reset plugin credentials before supplying the configured password"
    );
    assert!(runtime.plugin().handshake_complete);
    assert_eq!(runtime.transform(b"\x00\x10").unwrap(), [0xFF, 0xEF]);
    assert_eq!(runtime.restored_input_length(2).unwrap(), 2);
    assert_eq!(runtime.restore(&[0xFF, 0xEF]).unwrap(), b"\x00\x10");

    assert_eq!(
        output.filled(),
        [
            0x08, 0x00, // password length, little-endian
            b'p', b'a', b's', b's', b'w', b'o', b'r', b'd',
        ]
    );
}

#[test]
fn dsm_runtime_activates_legacy_cipher_without_a_challenge() {
    let mut runtime = DsmRuntime::new_for(TestDsmPlugin::default(), None, SecurityType::DSM_PLUGIN_OLD);

    runtime.activate_legacy();

    assert!(!runtime.plugin().handshake_complete);
    assert_eq!(runtime.transform(b"\x00").unwrap(), [0xFF]);
}

#[test]
fn dsm_runtime_waits_for_terminal_response_before_exposing_cipher() {
    let mut runtime = DsmRuntime::new(
        TestDsmPlugin {
            expects_challenge: true,
            ..Default::default()
        },
        Some(Secret::new("password".to_owned())),
    );
    let mut output = ironvnc_core::WriteBuf::new();

    runtime.mark_transport_as_upgraded();
    runtime
        .step(&[0x03, 0x00, b'a', b'b', b'c', 0x02], &mut output)
        .expect("DSM response should succeed");
    assert!(runtime.transform(b"\x00").is_err());

    output.clear();
    runtime
        .step(&[], &mut output)
        .expect("DSM cipher activation should succeed");
    assert!(runtime.plugin().handshake_complete);
    assert!(runtime.transform(b"\x00").is_err());
}

// Drives the recorded RSA-AES (RA2) handshake with server-key verification opted in. The shared
// `connect` loop can't drive the resulting pause, so this uses a small custom driver: when the
// handshake stops with no frame to read, it surfaces the server key, we approve it, and the
// handshake resumes and completes exactly as the non-verifying case does.
#[tokio::test]
async fn rsa_aes_server_key_approval() {
    use ironvnc_connector::{ClientConnectorState, Sequence as _};

    let TestCase {
        stream,
        mut connector,
        result: expected_result,
    } = rsa_aes_real_test_case(true);

    let mut framed = LocalTokioFramed::new(stream);
    let mut buf = ironvnc_core::WriteBuf::new();
    let mut server_key_seen = false;

    loop {
        buf.clear();

        if let Some(next_frame_info) = connector.next_frame_info() {
            let pdu = loop {
                match framed
                    .read_frame(|data| next_frame_info.frame_length(data))
                    .await
                    .expect("read frame")
                {
                    Some(frame) => break frame,
                    None => continue,
                }
            };
            connector.step(&pdu, &mut buf).expect("step");
        } else if let Some(server_key) = connector.pending_server_key() {
            // The handshake paused so we can verify the server's RSA key before it proceeds (and
            // before any credentials are sent).
            assert!(!server_key.modulus.is_empty(), "server key modulus should be present");
            // The exponent is surfaced minimally encoded (canonical), not padded to the modulus
            // width — a standard 65537 must be exactly `01 00 01`.
            assert_eq!(
                server_key.public_exponent,
                [1, 0, 1],
                "server key exponent should be the canonical (unpadded) encoding"
            );
            server_key_seen = true;
            connector.approve_server_key();
            continue; // approval produces no output; resume on the next iteration
        } else {
            connector.step_no_input(&mut buf).expect("step_no_input");
        }

        framed.write_all(buf.filled()).await.expect("write response");

        if let ClientConnectorState::Connected { version, security, .. } = &connector.state {
            assert_eq!(*version, expected_result.version, "version mismatch");
            assert_eq!(*security, expected_result.security, "security type mismatch");
            break;
        }
    }

    assert!(
        server_key_seen,
        "the handshake never paused for server-key approval despite opting in"
    );
}

// Drives the DSM plugin path (security type 115) through the connector-owned challenge and cipher
// transition. The native adapter remains testable through `TestDsmPlugin`, while the connector
// supplies complete wire frames to the runtime and writes its response/password phases.
#[tokio::test]
async fn dsm_plugin_reaches_transport_upgrade_then_resumes_handshake() {
    use ironvnc_connector::{ClientConnectorState, Sequence as _, State as _};

    let stream = MockStream::new()
        .with(ProtocolVersion::V3_8)
        .with(SecurityListV37::Success {
            security_types: vec![SecurityType::DSM_PLUGIN],
        });

    let mut connector = ClientConnector::new(
        GenericAuthIdentity {
            password: Some(Secret::new("password".into())),
            ..Default::default()
        },
        Box::new(DsmRuntimeSecuritySelector),
        Box::new(Rfc6143ClientInitCreator),
        Box::new(Rfc6143ServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );

    let mut framed = LocalTokioFramed::new(stream);
    let mut buf = ironvnc_core::WriteBuf::new();

    // Drive the version + security exchange until the connector parks in TransportUpgrade.
    loop {
        buf.clear();

        if let Some(next_frame_info) = connector.next_frame_info() {
            let pdu = loop {
                match framed
                    .read_frame(|data| next_frame_info.frame_length(data))
                    .await
                    .expect("read frame")
                {
                    Some(frame) => break frame,
                    None => continue,
                }
            };
            connector.step(&pdu, &mut buf).expect("step");
        } else {
            connector.step_no_input(&mut buf).expect("step_no_input");
        }

        framed.write_all(buf.filled()).await.expect("write response");

        assert!(
            !matches!(connector.state, ClientConnectorState::Failed),
            "connector unexpectedly failed before the DSM transport upgrade"
        );

        if matches!(connector.state, ClientConnectorState::TransportUpgrade { .. }) {
            break;
        }
    }

    // At the DSM upgrade boundary the connector reports security type 115, and the surfaced upgrade
    // type carries the same — this is what routes the resume in `mark_transport_as_upgraded`.
    assert_eq!(connector.security_type(), Some(SecurityType::DSM_PLUGIN));
    assert_eq!(
        connector
            .transport_upgrade_type()
            .map(|upgrade| upgrade.security_type()),
        Some(SecurityType::DSM_PLUGIN),
        "the DSM upgrade type should carry security type 115"
    );

    // The client would now install its initially pass-through plugin filter.
    connector.mark_transport_as_upgraded();

    assert!(
        matches!(connector.state, ClientConnectorState::SecurityHandshake { .. }),
        "after the DSM upgrade the connector should resume the DSM handshake, got {}",
        connector.state.name()
    );
    assert_eq!(connector.security_type(), Some(SecurityType::DSM_PLUGIN));
    assert!(
        connector.next_frame_info().is_some(),
        "the resumed DSM handshake should expect the plugin challenge"
    );

    // The response is cleartext. On the next input-less step the plugin enables its cipher and the
    // connector sends the optional password through that active transport.
    buf.clear();
    connector
        .step(&[0x03, 0x00, b'a', b'b', b'c', 0x00], &mut buf)
        .expect("DSM challenge step");
    assert_eq!(buf.filled(), [0x02, 0x00, 0xFE, 0xED]);

    buf.clear();
    connector.step_no_input(&mut buf).expect("DSM cipher activation step");
    assert_eq!(
        buf.filled(),
        [0x08, 0x00, b'p', b'a', b's', b's', b'w', b'o', b'r', b'd']
    );

    // Once the optional password has been emitted, the terminal runtime takes the connector to
    // WaitForSecurityResult, where the DSM SecurityResultDecoder expects its 4-byte status word.
    assert!(
        matches!(connector.state, ClientConnectorState::WaitForSecurityResult { .. }),
        "after the terminal DSM step the connector should be in WaitForSecurityResult, got {}",
        connector.state.name()
    );
    assert!(
        connector.next_frame_info().is_some(),
        "WaitForSecurityResult should expect the DSM 4-byte status word"
    );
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

    let mut client_connector = ClientConnector::new(
        Default::default(),
        Box::new(NoSecuritySelector),
        Box::new(Rfc6143ClientInitCreator),
        Box::new(Rfc6143ServerInitDecoderProvider),
        Box::new(IronSecurityResultDecoderProvider),
    );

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
    expected: Expect,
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
                verify_server_key: false,
            },
            Box::new(VncAuthenticationSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed",
                    kind: LogonFailure(
                        None,
                    ),
                    source: None,
                },
            }
        "#]],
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
                verify_server_key: false,
            },
            Box::new(VncAuthenticationSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed because of too many attempts",
                    kind: LogonFailure(
                        None,
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(UltraSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed",
                    kind: WrongPassword(
                        Some(
                            VncStr("authentication rejected"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(UltraSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed because of too many attempts",
                    kind: WrongPassword(
                        Some(
                            VncStr("authentication rejected"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed",
                    kind: WrongPassword(
                        Some(
                            VncStr("Authentication failed"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                verify_server_key: false,
            },
            Box::new(TightSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed because of too many attempts",
                    kind: WrongPassword(
                        Some(
                            VncStr("Authentication failed"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed",
                    kind: WrongPassword(
                        Some(
                            VncStr("Authentication failed"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed because of too many attempts",
                    kind: WrongPassword(
                        Some(
                            VncStr("Authentication failed"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed",
                    kind: LogonFailure(
                        Some(
                            VncStr("Some unknown message"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
                rand: Some(make_rand()),
                verify_server_key: false,
            },
            Box::new(VeNCryptSecuritySelector),
            Box::new(Rfc6143ClientInitCreator),
            Box::new(Rfc6143ServerInitDecoderProvider),
            Box::new(IronSecurityResultDecoderProvider),
        ),
        expected: expect![[r#"
            Custom {
                kind: Other,
                error: Error {
                    context: "security handshake failed because of too many attempts",
                    kind: LogonFailure(
                        Some(
                            VncStr("Some unknown message"),
                        ),
                    ),
                    source: None,
                },
            }
        "#]],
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
        expected,
    } = test_case;

    let mut framed = LocalTokioFramed::new(stream);

    match ironvnc_async::connector::connect(&mut framed, &mut connector).await {
        Ok(_) => unreachable!("connect must end with error"),
        Err(err) => {
            expected.assert_debug_eq(&err);
        }
    }
}

#[test]
fn dsm_selector_prefers_dsm_when_offered() {
    let handshake = DsmSecuritySelector
        .select_security(
            &[
                SecurityType::VNC_AUTHENTICATION,
                SecurityType::DSM_PLUGIN_OLD,
                SecurityType::DSM_PLUGIN,
            ],
            ProtocolVersion::V3_8,
            &mut GenericAuthIdentity::default(),
        )
        .unwrap()
        .expect("a handshake");
    assert_eq!(handshake.security_type(), SecurityType::DSM_PLUGIN);
}

#[test]
fn dsm_selector_uses_legacy_dsm_when_the_integrated_type_is_absent() {
    let handshake = DsmSecuritySelector
        .select_security(
            &[SecurityType::VNC_AUTHENTICATION, SecurityType::DSM_PLUGIN_OLD],
            ProtocolVersion::V3_8,
            &mut GenericAuthIdentity::default(),
        )
        .unwrap()
        .expect("a handshake");
    assert_eq!(handshake.security_type(), SecurityType::DSM_PLUGIN_OLD);
}

#[test]
fn dsm_selector_falls_back_when_dsm_absent() {
    let handshake = DsmSecuritySelector
        .select_security(&[SecurityType::NONE], ProtocolVersion::V3_8, &mut {
            GenericAuthIdentity::default()
        })
        .unwrap()
        .expect("a handshake");
    assert_eq!(handshake.security_type(), SecurityType::NONE);
}

#[test]
fn default_selector_never_selects_dsm() {
    // The default selector must ignore DSM (115) entirely — a plugin-less client offered only
    // DSM fails as unsupported rather than entering a transport upgrade it cannot complete.
    let selected = IronSecuritySelector
        .select_security(&[SecurityType::DSM_PLUGIN], ProtocolVersion::V3_8, &mut {
            GenericAuthIdentity::default()
        })
        .unwrap();
    assert!(selected.is_none(), "default selector must not select DSM");
}

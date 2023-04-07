use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::BytesMut;
use ironvnc_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityListV37, SecurityResultV33, SecurityResultV38, SecurityType,
};
use ironvnc_pdu::initialisation::{OwnedServerInit, ServerInit};
use ironvnc_pdu::pixel_format::{BitsPerPixel, PixelFormat};
use ironvnc_pdu::security::VncAuthenticationChallenge;
use ironvnc_pdu::string::VncStr;
use ironvnc_pdu::PduEncode;
use ironvnc_session::client::{ClientConnector, GenericAuthIdentity, SecurityHandshake, SecuritySelector};
use ironvnc_session::security_handshake::{NoSecurityHandshake, VncAuthenticationHandshake};
use ironvnc_session_async::connector::ConnectionResult;
use rstest::rstest;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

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

    fn with<M: PduEncode>(mut self, message: M) -> Self {
        let mut dst = BytesMut::new();
        ironvnc_pdu::encode_frame(&message, &mut dst).expect(message.hint().as_str());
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

#[derive(Debug)]
pub struct NoSecuritySelector;

impl SecuritySelector for NoSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        _: ProtocolVersion,
        _: GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake>> {
        if types.contains(&SecurityType::NONE) {
            Some(Box::new(NoSecurityHandshake))
        } else {
            None
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
    }
}

#[derive(Debug)]
pub struct VncAuthenticationSecuritySelector;

impl SecuritySelector for VncAuthenticationSecuritySelector {
    fn select_security(
        &self,
        types: &[SecurityType],
        _: ProtocolVersion,
        auth_identity: GenericAuthIdentity,
    ) -> Option<Box<dyn SecurityHandshake>> {
        if types.contains(&SecurityType::VNC_AUTHENTICATION) {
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
        connector: ClientConnector::new().with_security_selector(NoSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::NONE,
            server_init: server_init(),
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
        connector: ClientConnector::new().with_security_selector(NoSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::NONE,
            server_init: server_init(),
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
        connector: ClientConnector::from_auth_identity(GenericAuthIdentity {
            password: Some("password".to_owned().into()),
        })
        .with_security_selector(VncAuthenticationSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::VNC_AUTHENTICATION,
            server_init: server_init(),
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
        connector: ClientConnector::from_auth_identity(GenericAuthIdentity {
            password: Some("password".to_owned().into()),
        })
        .with_security_selector(VncAuthenticationSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::VNC_AUTHENTICATION,
            server_init: server_init(),
        },
    }
}

#[rstest]
#[timeout(Duration::from_millis(100))]
#[case::v38_no_security(v38_no_security_case())]
#[case::v33_no_security(v33_no_security_case())]
#[case::v38_vnc_authentication(v38_vnc_authentication_security_case())]
#[case::v33_vnc_authentication(v33_vnc_authentication_security_case())]
// TODO: other cases
#[tokio::test]
async fn connect(#[case] test_case: TestCase) {
    let result = ironvnc_session_async::connector::connect(test_case.stream, test_case.connector)
        .await
        .expect("connection result");
    assert_eq!(result, test_case.result);
}

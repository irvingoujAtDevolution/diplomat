use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::BytesMut;
use ironvnc_pdu::handshake::{
    ProtocolVersion, SecurityChoiceV33, SecurityListV37, SecurityResultV33, SecurityResultV38, SecurityType,
};
use ironvnc_pdu::PduEncode;
use ironvnc_session::client::{ClientConnector, NoSecurityHandshake, SecurityHandshake, SecuritySelector};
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
        let mut dst = BytesMut::with_capacity(message.frame_length());
        message.encode(&mut dst).expect(message.hint().as_str());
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
    ) -> Option<(SecurityType, Box<dyn SecurityHandshake>)> {
        if types.contains(&SecurityType::NONE) {
            Some((SecurityType::NONE, Box::new(NoSecurityHandshake)))
        } else {
            None
        }
    }

    fn boxed_clone(&self) -> Box<dyn SecuritySelector> {
        Box::new(Self)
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
            .with(SecurityResultV38::Ok), // TODO: add ServerInit message
        connector: ClientConnector::new().with_security_selector(NoSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_8,
            security: SecurityType::NONE,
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
            .with(SecurityResultV33::Ok), // TODO: add ServerInit message
        connector: ClientConnector::new().with_security_selector(NoSecuritySelector),
        result: ConnectionResult {
            version: ProtocolVersion::V3_3,
            security: SecurityType::NONE,
        },
    }
}

#[rstest]
#[timeout(Duration::from_millis(100))]
#[case::v38_no_security(v38_no_security_case())]
#[case::v33_no_security(v33_no_security_case())]
// TODO: other cases
#[tokio::test]
async fn connect(#[case] test_case: TestCase) {
    // TODO: uncomment once done
    // let result = ironvnc_session_async::connector::connect(test_case.stream, test_case.connector)
    //     .await
    //     .expect("connection result");
    // assert_eq!(result, test_case.result);

    // TODO: remove this once connection sequence is fully implemented
    let error = ironvnc_session_async::connector::connect(test_case.stream, test_case.connector)
        .await
        .unwrap_err()
        .into_inner()
        .expect("source");
    let error = error.downcast_ref::<ironvnc_session::Error>().expect("session error");
    assert_eq!(error.context, "ClientInit not yet implemented");
    assert_eq!(error.state.as_ref().unwrap().name(), "WaitForSecurityResult");
    let _ = test_case.result;
}

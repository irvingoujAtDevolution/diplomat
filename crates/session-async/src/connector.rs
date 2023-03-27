use std::io;

use bytes::BytesMut;
#[cfg(feature = "futures")]
use futures_util::io::{AsyncRead, AsyncWrite};
use ironvnc_pdu::handshake::{ProtocolVersion, SecurityType};
use ironvnc_pdu::initialisation::ServerInit;
use ironvnc_session::client::{ClientConnector, ClientConnectorState};
use ironvnc_session::{NextFrameInfo, StateMachine as _};
#[cfg(feature = "tokio")]
use tokio::io::{AsyncRead, AsyncWrite};

use crate::framed::Framed;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionResult {
    pub version: ProtocolVersion,
    pub security: SecurityType,
    pub server_init: ServerInit,
}

#[instrument(skip_all, fields(version))]
pub async fn connect<S>(stream: S, mut connector: ClientConnector) -> io::Result<ConnectionResult>
where
    S: Unpin + AsyncRead + AsyncWrite,
{
    let mut framed = Framed::new(stream);
    let mut dst = BytesMut::new();

    info!("Begin connection procedure");

    while !connector.state().is_terminal() {
        debug!(connector.state = connector.state().name(), "Wait for next frame");

        let n_read = framed.read().await?;

        match connector.next_frame_info(framed.peek()) {
            NextFrameInfo::KnownLength {
                len: frame_length,
                hint: frame_hint,
            } => {
                trace!(frame_length, frame_hint = frame_hint.as_str(), "Read frame");
                let frame = framed.read_exact(frame_length).await?;
                trace!("Frame received");

                connector.step(frame, &mut dst)?;

                if let ClientConnectorState::ExchangeSecurity { version } = connector.state {
                    tracing::Span::current().record("version", version.to_string());
                }

                trace!("Frame processed");

                let response = dst.split().freeze();
                trace!(response_len = response.len(), "Send response");
                framed.write_all(&response).await?;
            }
            NextFrameInfo::UnknownLength { hint: frame_hint } => {
                trace!(frame_hint = frame_hint.as_str(), "Read {n_read} bytes. Not enough...");
            }
            NextFrameInfo::Unexpected => break,
        }

        if n_read == 0 {
            debug!("EOF detected");

            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "connection sequence ended prematurely",
            ));
        }
    }

    info!("Connected with success");

    // Ensures there are no leftovers
    let _ = framed.into_inner_no_leftover();

    let ClientConnectorState::Connected { version, security, server_init } = connector.state else {
        return Err(ironvnc_session::Error::new("Unexpected state").with_state(&connector.state).into());
    };

    Ok(ConnectionResult {
        version,
        security,
        server_init,
    })
}

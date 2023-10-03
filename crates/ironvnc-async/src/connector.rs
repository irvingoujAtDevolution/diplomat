use std::fmt::Debug;
use std::io;

use ironvnc_connector::client::{ClientConnector, ClientConnectorState};
use ironvnc_connector::{Error, NextFrameInfo, Sequence as _};
use ironvnc_pdu::handshake::{ProtocolVersion, SecurityType};
use ironvnc_pdu::initialisation::OwnedServerInit;

use crate::framed::Framed;
use crate::transport::AsyncReadWrite;

#[derive(Debug, PartialEq)]
pub struct ConnectionResult {
    pub version: ProtocolVersion,
    pub security: SecurityType,
    pub server_init: OwnedServerInit,
}

#[derive(Debug, PartialEq)]
pub enum ConnectionState {
    Connected(ConnectionResult),
    TransportUpgrade,
}

#[instrument(skip_all, fields(version))]
pub async fn connect<S>(stream: &mut S, connector: &mut ClientConnector) -> io::Result<ConnectionState>
where
    S: Unpin + AsyncReadWrite + 'static,
{
    let mut framed = Framed::new(stream);
    let mut buf = Vec::new();

    trace!("Begin connection procedure");

    while !connector.state().is_terminal() && !connector.is_transport_upgrade() {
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

                let response_len = connector.step(&frame, &mut buf)?;
                let response = &buf[..response_len];

                if let ClientConnectorState::ExchangeSecurity { version } = connector.state {
                    tracing::Span::current().record("version", version.to_string());
                }

                trace!("Frame processed");

                trace!(response_len, "Send response");
                framed.write_all(response).await?;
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

    // Ensures there are no leftovers
    let _ = framed.into_inner_no_leftover();

    if connector.is_transport_upgrade() {
        info!("Transport upgrade is required");
        return Ok(ConnectionState::TransportUpgrade);
    }

    match &connector.state {
        ClientConnectorState::Connected {
            version,
            security,
            server_init,
        } => {
            debug!(%version, %security, ?server_init, "Connected with success");
            Ok(ConnectionState::Connected(ConnectionResult {
                version: *version,
                security: *security,
                server_init: server_init.clone(),
            }))
        }
        _ => Err(Error::new("unexpected state").into()),
    }
}

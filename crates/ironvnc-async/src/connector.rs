use std::fmt::Debug;
use std::io;

use bytes::Bytes;
use ironvnc_connector::client::{ClientConnector, ClientConnectorState};
use ironvnc_connector::{Error, NextFrameInfo, Sequence as _, State};
use ironvnc_pdu::handshake::{ProtocolVersion, SecurityType};
use ironvnc_pdu::initialisation::OwnedServerInit;
use tokio::io::AsyncRead;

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

        let response_len = if let Some(next_frame_info) = connector.next_frame_info() {
            debug!(
                connector.state = connector.state.name(),
                hint = ?next_frame_info.hint(),
                "Wait for PDU"
            );
            let pdu = read_next_frame(&mut framed, next_frame_info).await?;

            trace!(length = pdu.len(), "PDU received");

            connector.step(&pdu, &mut buf)?
        } else {
            connector.step_no_input(&mut buf)?
        };

        let response = &buf[..response_len];

        if let ClientConnectorState::ExchangeSecurity { version } = connector.state {
            tracing::Span::current().record("version", version.to_string());
        }

        trace!("Frame processed");

        trace!(response_len, "Send response");
        framed.write_all(response).await?;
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

async fn read_next_frame<R: AsyncRead + Unpin>(
    framed: &mut Framed<R>,
    framed_info: NextFrameInfo,
) -> io::Result<Bytes> {
    loop {
        match framed_info.frame_length(framed.peek()) {
            Ok(length) => {
                return framed.read_exact(length).await;
            }
            Err(ironvnc_pdu::Error::NotEnoughBytes {
                name,
                received,
                expected,
            }) => {
                trace!("Need more data to parse {name}(received: {received}, expected: {expected})");
                let len = framed.read().await?;

                // Handle EOF
                if len == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "connection sequence ended prematurely",
                    ));
                }
            }
            Err(err) => return Err(io::Error::from(err)),
        };
    }
}

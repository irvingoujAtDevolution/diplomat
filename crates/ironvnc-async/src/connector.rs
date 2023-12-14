use std::fmt::Debug;
use std::io;

use bytes::Bytes;
use ironvnc_connector::client::{ClientConnector, ClientConnectorState};
use ironvnc_connector::security_handshake::TransportUpgradeType;
use ironvnc_connector::{NextFrameInfo, Sequence as _, State};
use ironvnc_core::{SecurityType, WriteBuf};
use ironvnc_rfc6143_pdu::handshake::ProtocolVersion;
use ironvnc_rfc6143_pdu::initialisation::OwnedServerInit;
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
pub enum ConnectionState<'a> {
    Connected(ConnectionResult),
    TransportUpgrade(&'a mut TransportUpgradeType),
}

#[instrument(skip_all, fields(version))]
pub async fn connect<'a, S>(stream: &mut S, connector: &'a mut ClientConnector) -> io::Result<ConnectionState<'a>>
where
    S: Unpin + AsyncReadWrite + 'static,
{
    let mut framed = Framed::new(stream);
    let mut buf = WriteBuf::new();

    trace!("Begin connection procedure");

    loop {
        debug!(connector.state = connector.state().name(), "Wait for next frame");

        // Reset "filled" cursor prior to re-using the buffer.
        buf.clear();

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

        let response = buf.filled();
        debug_assert_eq!(response.len(), response_len);

        trace!("Frame processed");

        trace!(response_len, "Send response");
        framed.write_all(response).await?;

        match &connector.state {
            ClientConnectorState::ExchangeSecurity { version } => {
                tracing::Span::current().record("version", version.to_string());
            }
            ClientConnectorState::TransportUpgrade { .. } => {
                info!("Transport upgrade is required");

                // Ensure there are no leftovers.
                let _ = framed.into_inner_no_leftover();

                let ClientConnectorState::TransportUpgrade { upgrade_type, .. } = &mut connector.state else {
                    // NOTE: Borrow checker "problem case 3", will be addressed by Polonius
                    // https://github.com/rust-lang/rfcs/blob/master/text/2094-nll.md#problem-case-3-conditional-control-flow-across-functions
                    unreachable!("just (safely) working around borrow checker limitations")
                };

                return Ok(ConnectionState::TransportUpgrade(upgrade_type));
            }
            ClientConnectorState::Connected {
                version,
                security,
                server_init,
            } => {
                debug!(%version, %security, ?server_init, "Connected with success");

                // Ensure there are no leftovers.
                let _ = framed.into_inner_no_leftover();

                return Ok(ConnectionState::Connected(ConnectionResult {
                    version: *version,
                    security: *security,
                    server_init: server_init.clone(),
                }));
            }
            _ => continue,
        }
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
            Err(ironvnc_core::Error::NotEnoughBytes {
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

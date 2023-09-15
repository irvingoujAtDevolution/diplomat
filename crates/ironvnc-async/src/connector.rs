use std::fmt::Debug;
use std::io;

#[cfg(feature = "futures")]
use futures_util::io::{AsyncRead, AsyncWrite};
use ironvnc_connector::client::{ClientConnector, ClientConnectorState};
use ironvnc_connector::{Error, NextFrameInfo, Sequence as _};
use ironvnc_pdu::client::ClientPdu;
use ironvnc_pdu::encoding::EncodingSet;
use ironvnc_pdu::handshake::{ProtocolVersion, SecurityType};
use ironvnc_pdu::initialisation::OwnedServerInit;
use ironvnc_pdu::server::{MandatoryServerMessage, MandatoryServerMessageContext};
use ironvnc_pdu::{IntoOwnedPdu, Pdu, PduDecodeWithContext, PduEncode, PduWithContext};
#[cfg(feature = "tokio")]
use tokio::io::{AsyncRead, AsyncWrite};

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

    info!("Begin connection procedure");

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

    info!("Connected with success");

    match &connector.state {
        ClientConnectorState::Connected {
            version,
            security,
            server_init,
        } => Ok(ConnectionState::Connected(ConnectionResult {
            version: *version,
            security: *security,
            server_init: server_init.clone(),
        })),
        _ => Err(Error::new("unexpected state").into()),
    }
}

pub async fn receive_server_message<S, E>(
    framed: &mut Framed<S>,
    context: &MandatoryServerMessageContext,
) -> io::Result<MandatoryServerMessage<'static, E>>
where
    S: Unpin + AsyncRead,
    E: EncodingSet + 'static,
{
    info!("Begin read server message");

    loop {
        let n_read = framed.read().await?;

        match NextFrameInfo::expected(
            <MandatoryServerMessage<'_, E> as PduWithContext>::find_frame_length(context, framed.peek()).ok(),
            MandatoryServerMessage::<E>::HINT,
        ) {
            NextFrameInfo::KnownLength {
                len: frame_length,
                hint: frame_hint,
            } => {
                trace!(frame_length, frame_hint = frame_hint.as_str(), "Read frame");
                let frame = framed.read_exact(frame_length).await?;
                trace!("Server message frame received");

                return Ok(MandatoryServerMessage::<E>::decode_with_context(context, &frame)?.into_owned_pdu());
            }
            NextFrameInfo::UnknownLength { hint: frame_hint } => {
                trace!(frame_hint = frame_hint.as_str(), "Read {n_read} bytes. Not enough...");
            }
            NextFrameInfo::Unexpected => {
                // this branch should never be executed because NextFrameInfo::expected method
                // returns either NextFrameInfo::KnownLength or NextFrameInfo::UnknownLength
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "Unexpected next frame"));
            }
        }

        if n_read == 0 {
            debug!("EOF detected");

            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "connection sequence ended prematurely",
            ));
        }
    }
}

pub async fn send_client_message<T: PduEncode + ClientPdu, S>(framed: &mut Framed<S>, message: T) -> io::Result<()>
where
    S: Unpin + AsyncWrite,
{
    let message_len = message.frame_length();
    let mut buff = vec![0; message_len];

    let written = message.encode(&mut buff)?;

    framed.write_all(&buff[0..written]).await?;

    Ok(())
}

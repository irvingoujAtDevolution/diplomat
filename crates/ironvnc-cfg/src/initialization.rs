use ironard_impl::ArdServerInitDecoder;
use ironard_pdu::{ArdClientInit, ArdClientInitFlags};
use irontightvnc_impl::TightServerInitDecoder;
use ironvnc_connector::{
    ClientInitCreator, ConnectorError, ConnectorErrorExt as _, NextFrameInfo, SecurityResultDecoder,
    SecurityResultDecoderProvider, ServerInitDecoder, ServerInitDecoderProvider, expect_next_frame,
};
use ironvnc_core::{Decode as _, SecurityType};
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use ironvnc_rfc6143_pdu::handshake::{ProtocolVersion, SecurityResultV33, SecurityResultV38};
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, Rfc6143ClientInit};

#[derive(Debug)]
pub struct IronClientInitCreator;

impl ClientInitCreator for IronClientInitCreator {
    fn create(&self, protocol_version: ProtocolVersion) -> Box<dyn ClientInit> {
        match protocol_version {
            ProtocolVersion::V_ARD => Box::new(ArdClientInit {
                // Do not advertise SELECT: we do not implement the ARD session-select handshake, and
                // advertising it makes the server enable ARD_SESSION_SELECT_INFO and send a
                // session-select response that desyncs the stream ("unknown encoding type").
                flags: ArdClientInitFlags::SHARED | ArdClientInitFlags::ENHANCED,
            }),
            _ => Box::new(Rfc6143ClientInit { shared_flag: true }),
        }
    }
}

#[derive(Debug)]
pub struct IronServerInitDecoderProvider;

impl ServerInitDecoderProvider for IronServerInitDecoderProvider {
    fn create(&self, protocol_version: ProtocolVersion, security_type: SecurityType) -> Box<dyn ServerInitDecoder> {
        if protocol_version == ProtocolVersion::V_ARD {
            return Box::new(ArdServerInitDecoder);
        };

        match security_type {
            SecurityType::TIGHT => Box::new(TightServerInitDecoder),
            _ => Box::new(Rfc6143ServerInitDecoder),
        }
    }
}

/// Default [`SecurityResultDecoderProvider`] that selects between the RFC 6143 v3.3 (bare 4-byte
/// status) and v3.8 (status + reason string) decoders based on the protocol version. For DSM
/// (security type 115) it provides a DSM-specific decoder that interprets the 4-byte plugin status
/// word.
#[derive(Debug)]
pub struct IronSecurityResultDecoderProvider;

impl SecurityResultDecoderProvider for IronSecurityResultDecoderProvider {
    fn create(&self, protocol_version: ProtocolVersion, security_type: SecurityType) -> Box<dyn SecurityResultDecoder> {
        if security_type == SecurityType::DSM_PLUGIN {
            return Box::new(DsmSecurityResultDecoder);
        }

        if protocol_version >= ProtocolVersion::V3_8 && protocol_version != ProtocolVersion::V_ARD {
            Box::new(Rfc6143SecurityResultDecoderV38)
        } else {
            Box::new(Rfc6143SecurityResultDecoderV33)
        }
    }
}

/// Decodes the RFB 3.8 security result (4-byte status + variable-length reason string on failure).
#[derive(Debug)]
struct Rfc6143SecurityResultDecoderV38;

impl SecurityResultDecoder for Rfc6143SecurityResultDecoderV38 {
    fn decode(&self, src: &[u8]) -> Result<ironvnc_connector::SecurityResult, ConnectorError> {
        let pdu = SecurityResultV38::decode(src).map_err(ConnectorError::payload)?;
        Ok(match pdu {
            SecurityResultV38::Ok => ironvnc_connector::SecurityResult::Ok,
            SecurityResultV38::Failed { reason } => ironvnc_connector::SecurityResult::Failed {
                reason: Some(reason.into_owned()),
            },
            SecurityResultV38::FailedTooManyAttempts { reason } => {
                ironvnc_connector::SecurityResult::FailedTooManyAttempts {
                    reason: Some(reason.into_owned()),
                }
            }
        })
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        Some(expect_next_frame!(SecurityResultV38))
    }
}

/// Decodes the RFB 3.3 security result (bare 4-byte status, no reason string).
#[derive(Debug)]
struct Rfc6143SecurityResultDecoderV33;

impl SecurityResultDecoder for Rfc6143SecurityResultDecoderV33 {
    fn decode(&self, src: &[u8]) -> Result<ironvnc_connector::SecurityResult, ConnectorError> {
        let pdu = SecurityResultV33::decode(src).map_err(ConnectorError::payload)?;
        Ok(match pdu {
            SecurityResultV33::Ok => ironvnc_connector::SecurityResult::Ok,
            SecurityResultV33::Failed => ironvnc_connector::SecurityResult::Failed { reason: None },
            SecurityResultV33::FailedTooManyAttempts => {
                ironvnc_connector::SecurityResult::FailedTooManyAttempts { reason: None }
            }
        })
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        Some(expect_next_frame!(SecurityResultV33))
    }
}

/// The UltraVNC DSM "continue" status: after the plugin handshake, the server may layer a further
/// authentication (e.g. MS-Logon) and re-negotiate a security type over the ciphered transport.
const DSM_AUTH_CONTINUE: u32 = 0xFFFF_FFFF;
/// The DSM "authenticated" status: the plugin handshake alone completed authentication.
const DSM_AUTH_OK: u32 = 0x0000_0000;

/// Decodes the UltraVNC DSM plugin post-cipher status word (4 bytes, big-endian).
///
/// - `0x00000000` → [`SecurityResult::Ok`] (plugin auth alone is sufficient)
/// - `0xFFFFFFFF` → [`SecurityResult::Restart`] (the connector re-enters security negotiation)
/// - anything else → [`SecurityResult::Failed`]
#[derive(Debug)]
struct DsmSecurityResultDecoder;

impl SecurityResultDecoder for DsmSecurityResultDecoder {
    fn decode(&self, src: &[u8]) -> Result<ironvnc_connector::SecurityResult, ConnectorError> {
        if src.len() < 4 {
            return Err(ConnectorError::payload(ironvnc_core::Error::NotEnoughBytes {
                name: "DsmSecurityResult",
                received: src.len(),
                expected: 4,
            }));
        }

        let status = u32::from_be_bytes([src[0], src[1], src[2], src[3]]);
        tracing::debug!(
            status = format_args!("{status:#010x}"),
            "Received DSM plugin auth status"
        );

        match status {
            DSM_AUTH_OK => Ok(ironvnc_connector::SecurityResult::Ok),
            DSM_AUTH_CONTINUE => Ok(ironvnc_connector::SecurityResult::Restart),
            other => Err(ConnectorError::reason(
                "unexpected DSM plugin auth status",
                alloc::format!("expected 0x00000000 (ok) or 0xffffffff (continue), got {other:#010x}"),
            )),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        // The DSM status word is a bare 4-byte value; reuse SecurityResultV33's fixed 4-byte framing.
        Some(expect_next_frame!(SecurityResultV33))
    }
}

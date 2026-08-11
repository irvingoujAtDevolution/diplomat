use ironard_impl::ArdServerInitDecoder;
use ironard_pdu::{
    ARD_SESSION_SELECT_INFO, ArdClientInit, ArdClientInitFlags, ArdSessionSelect, ArdSessionSelectInfo,
    ArdSessionSelectResponse, ArdSessionTarget as PduArdSessionTarget, OwnedArdServerInit,
};
use irontightvnc_impl::TightServerInitDecoder;
use ironvnc_connector::{
    ClientInitCreator, ConnectorError, ConnectorErrorExt as _, NextFrameInfo, PostServerInitHandshake,
    SecurityResultDecoder, SecurityResultDecoderProvider, ServerInitDecoder, ServerInitDecoderProvider,
    expect_next_frame,
};
use ironvnc_core::{Decode as _, Encode as _, SecurityType, WriteBuf};
use ironvnc_rfc6143_impl::Rfc6143ServerInitDecoder;
use ironvnc_rfc6143_pdu::handshake::{ProtocolVersion, SecurityResultV33, SecurityResultV38};
use ironvnc_rfc6143_pdu::initialisation::{ClientInit, Rfc6143ClientInit, ServerInit};

use crate::{ArdSessionSelection, ArdSessionTarget};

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

/// Client-init creator that opts into ARD session selection.
///
/// The standard [`IronClientInitCreator`] is deliberately left unchanged so existing ARD
/// connections retain their established behavior.
#[derive(Debug)]
pub struct ArdSessionSelectingClientInitCreator {
    selection: ArdSessionSelection,
}

impl ArdSessionSelectingClientInitCreator {
    pub const fn new(selection: ArdSessionSelection) -> Self {
        Self { selection }
    }
}

impl ClientInitCreator for ArdSessionSelectingClientInitCreator {
    fn create(&self, protocol_version: ProtocolVersion) -> Box<dyn ClientInit> {
        if protocol_version == ProtocolVersion::V_ARD {
            Box::new(ArdClientInit {
                flags: ArdClientInitFlags::SHARED | ArdClientInitFlags::SELECT | ArdClientInitFlags::ENHANCED,
            })
        } else {
            Box::new(Rfc6143ClientInit { shared_flag: true })
        }
    }

    fn post_server_init(
        &self,
        protocol_version: ProtocolVersion,
        server_init: &dyn ServerInit,
    ) -> ironvnc_connector::ConnectorResult<Option<Box<dyn PostServerInitHandshake>>> {
        if protocol_version != ProtocolVersion::V_ARD {
            return Ok(None);
        }

        let server_init = server_init.boxed_clone().into_any_owned();
        let ard_server_init = server_init
            .downcast::<OwnedArdServerInit>()
            .map_err(|_| ConnectorError::general("ARD session selection requires an ARD ServerInit message"))?;

        if ard_server_init.server_flags & ARD_SESSION_SELECT_INFO == 0 {
            return Ok(None);
        }

        Ok(Some(Box::new(ArdSessionSelectHandshake::new(self.selection.clone()))))
    }
}

#[derive(Debug)]
enum ArdSessionSelectState {
    WaitForInfo,
    WaitForResponse,
    Complete,
}

#[derive(Debug)]
struct ArdSessionSelectHandshake {
    selection: ArdSessionSelection,
    state: ArdSessionSelectState,
}

impl ArdSessionSelectHandshake {
    const fn new(selection: ArdSessionSelection) -> Self {
        Self {
            selection,
            state: ArdSessionSelectState::WaitForInfo,
        }
    }
}

impl PostServerInitHandshake for ArdSessionSelectHandshake {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ironvnc_connector::ConnectorResult<usize> {
        match self.state {
            ArdSessionSelectState::WaitForInfo => {
                let _info = ArdSessionSelectInfo::decode(input).map_err(ConnectorError::payload)?;
                let target = match self.selection.target {
                    ArdSessionTarget::Console => PduArdSessionTarget::Console,
                    ArdSessionTarget::VirtualDisplay => PduArdSessionTarget::VirtualDisplay,
                };
                let written = ArdSessionSelect {
                    target,
                    computer_name: self.selection.computer_name,
                }
                .encode_buf(output)
                .map_err(ConnectorError::payload)?;
                self.state = ArdSessionSelectState::WaitForResponse;
                Ok(written)
            }
            ArdSessionSelectState::WaitForResponse => {
                let response = ArdSessionSelectResponse::decode(input).map_err(ConnectorError::payload)?;
                if response.status == ArdSessionSelectResponse::FAILURE_STATUS {
                    return Err(ConnectorError::reason(
                        "ARD session selection was rejected",
                        "server returned session-selection status 4",
                    ));
                }
                self.state = ArdSessionSelectState::Complete;
                Ok(0)
            }
            ArdSessionSelectState::Complete => Err(ConnectorError::general("ARD session selection already completed")),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match self.state {
            ArdSessionSelectState::WaitForInfo => Some(expect_next_frame!(ArdSessionSelectInfo)),
            ArdSessionSelectState::WaitForResponse => Some(expect_next_frame!(ArdSessionSelectResponse)),
            ArdSessionSelectState::Complete => None,
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self.state, ArdSessionSelectState::Complete)
    }
}

#[cfg(test)]
mod tests {
    use ironvnc_connector::ClientInitCreator as _;
    use ironvnc_core::{BitsPerPixel, PixelFormat, VncStr};

    use super::*;

    fn ard_server_init(server_flags: u32) -> OwnedArdServerInit {
        OwnedArdServerInit {
            framebuffer_width: 1,
            framebuffer_height: 1,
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
            server_flags,
            server_commands: [0; 16],
            name: VncStr::from_static(b"ARD"),
        }
    }

    #[test]
    fn default_ard_initialization_does_not_advertise_selection() {
        let encoded = IronClientInitCreator
            .create(ProtocolVersion::V_ARD)
            .encode_vec()
            .unwrap();
        assert_eq!(
            encoded,
            [ArdClientInitFlags::SHARED.bits() | ArdClientInitFlags::ENHANCED.bits()]
        );
    }

    #[test]
    fn selection_consumes_capabilities_then_requests_the_configured_target() {
        let creator =
            ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(ArdSessionTarget::VirtualDisplay));
        let client_init = creator.create(ProtocolVersion::V_ARD).encode_vec().unwrap();
        assert_eq!(
            client_init,
            [ArdClientInitFlags::SHARED.bits()
                | ArdClientInitFlags::SELECT.bits()
                | ArdClientInitFlags::ENHANCED.bits()]
        );

        let mut handshake = creator
            .post_server_init(ProtocolVersion::V_ARD, &ard_server_init(ARD_SESSION_SELECT_INFO))
            .expect("selection handshake must be created")
            .expect("selection capability must enable the handshake");
        assert_eq!(
            handshake
                .next_frame_info()
                .expect("capability frame expected")
                .frame_length(&[0, 3])
                .unwrap(),
            Some(5)
        );

        let mut output = WriteBuf::new();
        handshake.step(&[0, 3, 1, 2, 3], &mut output).unwrap();
        assert_eq!(output.filled().len(), 74);
        assert_eq!(output.filled()[8], 2);

        output.clear();
        handshake
            .step(
                &ArdSessionSelectResponse {
                    status: 0,
                    data: [0; 74],
                }
                .encode_vec()
                .unwrap(),
                &mut output,
            )
            .unwrap();
        assert!(handshake.is_terminal());
        assert!(handshake.next_frame_info().is_none());
    }

    #[test]
    fn selection_is_not_attempted_without_server_capability() {
        let creator = ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(ArdSessionTarget::Console));
        assert!(
            creator
                .post_server_init(ProtocolVersion::V_ARD, &ard_server_init(0))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn selection_rejection_is_reported() {
        let creator = ArdSessionSelectingClientInitCreator::new(ArdSessionSelection::new(ArdSessionTarget::Console));
        let mut handshake = creator
            .post_server_init(ProtocolVersion::V_ARD, &ard_server_init(ARD_SESSION_SELECT_INFO))
            .unwrap()
            .unwrap();
        let mut output = WriteBuf::new();
        handshake.step(&[0, 0], &mut output).unwrap();
        let rejection = ArdSessionSelectResponse {
            status: ArdSessionSelectResponse::FAILURE_STATUS,
            data: [0; 74],
        }
        .encode_vec()
        .unwrap();
        assert!(handshake.step(&rejection, &mut output).is_err());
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

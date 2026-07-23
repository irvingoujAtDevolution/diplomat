use alloc::boxed::Box;
use core::any::Any;

use ironvnc_connector::{ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, State, TransportUpgrade};
use ironvnc_core::{SecurityType, WriteBuf};

/// Transport-upgrade marker for a UltraVNC DSM encryption plugin.
///
/// Like VeNCrypt's TLS upgrade (and unlike RSA-AES) it carries **no context**: the client owns the
/// native plugin, runs the DSM challenge/response on the cleartext wire, and installs the cipher
/// stream itself. Rust only needs to expose the security type so the connector can route the resume
/// (see `ClientConnector::mark_transport_as_upgraded`).
#[derive(Debug)]
pub struct DsmTransportUpgradeType {
    security_type: SecurityType,
}

impl TransportUpgrade for DsmTransportUpgradeType {
    fn security_type(&self) -> SecurityType {
        self.security_type
    }
}

#[derive(Debug)]
enum DsmState {
    /// Before the cipher is on: the client must run the plugin auth. We surface `upgrade` so the
    /// connector parks in `TransportUpgrade`.
    AwaitingUpgrade { upgrade: Option<Box<dyn TransportUpgrade>> },
    /// Terminal. After the transport is upgraded, this handshake is done; the connector reads the
    /// DSM status word as a SecurityResult.
    Complete,
}

impl State for DsmState {
    fn name(&self) -> &'static str {
        match self {
            DsmState::AwaitingUpgrade { .. } => "AwaitingUpgrade",
            DsmState::Complete => "Complete",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, DsmState::Complete)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// UltraVNC DSM encryption-plugin security handshake (RFB security type 115 `DsmPlugin`, the modern
/// integrated-plugin interface).
///
/// The DSM plugin is a native, client-side component, so this handshake does **no** wire I/O in Rust
/// before the cipher is on: on its first (input-less) step it immediately requests a transport
/// upgrade, parking the connector in `TransportUpgrade`. The client then loads the plugin, runs the
/// DSM challenge/response on the cleartext wire, switches the cipher on, and the connector resumes
/// this handshake.
///
/// Post-cipher, the connector enters `WaitForSecurityResult` with a DSM-specific decoder that
/// interprets the 4-byte status word: `0x00000000` = authenticated (proceeds to ClientInit), or
/// `0xFFFFFFFF` = "continue" — the connector re-enters security negotiation so a further
/// authentication layer follows (e.g. MS-Logon) over the ciphered transport.
///
/// Only the integrated-plugin type 115 is in scope; the legacy type 114 (`DsmPluginOld`), whose
/// result is sequenced before the cipher is enabled, is not supported.
#[derive(Debug)]
pub struct DsmPluginSecurityHandshake {
    state: DsmState,
}

impl DsmPluginSecurityHandshake {
    pub fn new() -> Self {
        Self::default()
    }
}

impl Sequence for DsmPluginSecurityHandshake {
    fn step(&mut self, _input: &[u8], _output: &mut WriteBuf) -> ConnectorResult<usize> {
        match &mut self.state {
            // Nothing happens on the wire in Rust before the upgrade: the client runs the plugin
            // challenge/response. Leaving the upgrade marker in place lets the connector pick it up
            // via `transport_upgrade_type` and park in `TransportUpgrade`.
            DsmState::AwaitingUpgrade { .. } => Ok(0),
            // Terminal: the connector sees is_terminal() and transitions to WaitForSecurityResult.
            DsmState::Complete => Ok(0),
        }
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        None
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl SecurityHandshake<SecurityType> for DsmPluginSecurityHandshake {
    fn security_type(&self) -> SecurityType {
        SecurityType::DSM_PLUGIN
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if let DsmState::AwaitingUpgrade { upgrade } = &mut self.state {
            upgrade.take()
        } else {
            None
        }
    }

    fn mark_transport_as_upgraded(&mut self) {
        if matches!(self.state, DsmState::AwaitingUpgrade { .. }) {
            self.state = DsmState::Complete;
        }
    }
}

impl Default for DsmPluginSecurityHandshake {
    fn default() -> Self {
        Self {
            state: DsmState::AwaitingUpgrade {
                upgrade: Some(Box::new(DsmTransportUpgradeType {
                    security_type: SecurityType::DSM_PLUGIN,
                })),
            },
        }
    }
}

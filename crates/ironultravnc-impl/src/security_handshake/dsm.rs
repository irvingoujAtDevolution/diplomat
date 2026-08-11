use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::any::Any;
use core::mem;

use ironvnc_connector::{
    ConnectorError, ConnectorErrorExt as _, ConnectorResult, NextFrameInfo, SecurityHandshake, Sequence, State,
    TransportUpgrade,
};
use ironvnc_core::{Hint, Secret, SecurityType, WriteBuf};

/// The largest acceptable DSM challenge exchange count.
///
/// UltraVNC's integrated DSM protocol permits a plugin to request another challenge. Bound the
/// exchange so an untrusted server cannot keep a client in authentication indefinitely.
const MAX_DSM_CHALLENGES: usize = 128;
const MAX_DSM_PASSWORD_ATTEMPTS: usize = 3;

/// Result of providing an integrated DSM challenge to a plugin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DsmChallengeResult {
    /// The plugin accepted its configured password or does not need one.
    PasswordAccepted,
    /// The plugin needs the password configured through [`DsmPlugin::set_password`].
    PasswordRequired,
}

/// Response produced by an integrated DSM plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DsmResponse {
    /// Cleartext response data to send to the server.
    pub data: Vec<u8>,
    /// Whether the server will send another challenge.
    pub expects_challenge: bool,
}

/// Safe boundary for an UltraVNC DSM plugin implementation.
///
/// Implement this trait around a platform-native DSM plugin, or with a pure Rust implementation.
/// IronVNC deliberately does not load the native plugin ABI itself: that ABI passes plugin-owned
/// pointers and uses a Windows calling convention. The implementation owns the plugin's buffer
/// lifetime and cipher state, while [`DsmRuntime`] owns the DSM wire protocol.
pub trait DsmPlugin: core::fmt::Debug + Send + Sync {
    /// Configures password data for a plugin. `None` resets a prior password.
    fn set_password(&mut self, password: Option<&[u8]>) -> ConnectorResult<()>;

    /// Processes one server challenge.
    fn handle_challenge(&mut self, challenge: &[u8], sequence: usize) -> ConnectorResult<DsmChallengeResult>;

    /// Produces the response for a processed challenge.
    fn response(&mut self, sequence: usize) -> ConnectorResult<DsmResponse>;

    /// Enables transform/restore operations after each integrated-plugin response.
    ///
    /// This must be idempotent because a DSM plugin can request another challenge after a response.
    fn set_handshake_complete(&mut self) -> ConnectorResult<()>;

    /// Encrypts outgoing cleartext bytes.
    fn transform(&mut self, cleartext: &[u8]) -> ConnectorResult<Vec<u8>>;

    /// Returns the encrypted byte count that produces `cleartext_len` restored bytes.
    fn restored_input_length(&mut self, cleartext_len: usize) -> ConnectorResult<usize>;

    /// Restores one encrypted buffer returned by the transport.
    fn restore(&mut self, ciphertext: &[u8]) -> ConnectorResult<Vec<u8>>;
}

#[derive(Debug)]
struct DsmChallengeHint;

impl Hint for DsmChallengeHint {
    fn as_str(&self) -> &'static str {
        "DsmChallenge"
    }
}

static DSM_CHALLENGE_HINT: DsmChallengeHint = DsmChallengeHint;

fn find_dsm_challenge_frame_length(bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
    let Some(length_bytes) = bytes.get(..size_of::<u16>()) else {
        return Ok(None);
    };
    let challenge_length = usize::from(u16::from_le_bytes([length_bytes[0], length_bytes[1]]));

    Ok(Some(size_of::<u16>() + challenge_length + size_of::<u8>()))
}

/// Transport-upgrade marker for an UltraVNC DSM encryption plugin.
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

/// UltraVNC DSM encryption-plugin marker handshake.
///
/// The plugin's platform-specific implementation is kept outside the connector. On its first
/// input-less step this handshake requests a transport upgrade, allowing a host-managed adapter to
/// install a DSM cipher and run the plugin handshake itself. Use [`DsmRuntime`] when the connector
/// should drive the integrated type 115 challenge/response exchange.
///
/// Type 115 enters `WaitForSecurityResult` after the cipher is active. The DSM status word is
/// `0x00000000` for success or `0xFFFFFFFF` to continue with an inner security handshake.
///
/// Legacy type 114 has no integrated challenge exchange and no following `SecurityResult` in
/// FreeVNC's implementation. Once its cipher is installed, the connector sends `ClientInit` and
/// waits directly for `ServerInit`.
#[derive(Debug)]
pub struct DsmPluginSecurityHandshake {
    security_type: SecurityType,
    state: DsmState,
}

impl DsmPluginSecurityHandshake {
    pub fn new() -> Self {
        Self::new_for(SecurityType::DSM_PLUGIN)
    }

    /// # Panics
    ///
    /// Panics when `security_type` is not an UltraVNC DSM security type.
    pub fn new_for(security_type: SecurityType) -> Self {
        assert!(
            matches!(security_type, SecurityType::DSM_PLUGIN | SecurityType::DSM_PLUGIN_OLD),
            "DSM handshake requires a DSM security type"
        );

        Self {
            security_type,
            state: DsmState::AwaitingUpgrade {
                upgrade: Some(Box::new(DsmTransportUpgradeType { security_type })),
            },
        }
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
        self.security_type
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

    fn skips_security_result(&self) -> bool {
        self.security_type == SecurityType::DSM_PLUGIN_OLD
    }
}

impl Default for DsmPluginSecurityHandshake {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
enum DsmRuntimeState {
    AwaitingUpgrade {
        upgrade: Option<Box<dyn TransportUpgrade>>,
    },
    AwaitingChallenge {
        sequence: usize,
        reset_password: bool,
    },
    ActivateCipher {
        sequence: usize,
        passphrase_used: u8,
        expects_challenge: bool,
    },
    Complete,
}

impl State for DsmRuntimeState {
    fn name(&self) -> &'static str {
        match self {
            DsmRuntimeState::AwaitingUpgrade { .. } => "AwaitingUpgrade",
            DsmRuntimeState::AwaitingChallenge { .. } => "AwaitingChallenge",
            DsmRuntimeState::ActivateCipher { .. } => "ActivateCipher",
            DsmRuntimeState::Complete => "Complete",
        }
    }

    fn is_terminal(&self) -> bool {
        matches!(self, DsmRuntimeState::Complete)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Executes an UltraVNC DSM plugin handshake and exposes its activated cipher.
///
/// For security type 115, construct the runtime with a plugin-aware security selector. The
/// connector provides one complete DSM challenge at a time and writes each response before asking
/// the runtime to activate the cipher and send the optional password. This preserves UltraVNC's
/// transition point: the response is cleartext, while an optional password and further challenges
/// use the plugin cipher. Type 114 has no integrated exchange and activates when the transport is
/// upgraded.
#[derive(Debug)]
pub struct DsmRuntime<P> {
    plugin: P,
    password: Option<Secret<String>>,
    security_type: SecurityType,
    state: DsmRuntimeState,
    active: bool,
}

impl<P> DsmRuntime<P> {
    pub fn new(plugin: P, password: Option<Secret<String>>) -> Self {
        Self::new_for(plugin, password, SecurityType::DSM_PLUGIN)
    }

    /// # Panics
    ///
    /// Panics when `security_type` is not an UltraVNC DSM security type.
    pub fn new_for(plugin: P, password: Option<Secret<String>>, security_type: SecurityType) -> Self {
        assert!(
            matches!(security_type, SecurityType::DSM_PLUGIN | SecurityType::DSM_PLUGIN_OLD),
            "DSM runtime requires a DSM security type"
        );

        Self {
            plugin,
            password,
            security_type,
            state: DsmRuntimeState::AwaitingUpgrade {
                upgrade: Some(Box::new(DsmTransportUpgradeType { security_type })),
            },
            active: false,
        }
    }

    pub fn plugin(&self) -> &P {
        &self.plugin
    }

    pub fn plugin_mut(&mut self) -> &mut P {
        &mut self.plugin
    }

    pub fn into_plugin(self) -> P {
        self.plugin
    }
}

impl<P: DsmPlugin> DsmRuntime<P> {
    /// Activates a legacy type 114 plugin, which has no integrated wire handshake.
    pub fn activate_legacy(&mut self) {
        self.active = true;
    }

    /// Encrypts an outgoing buffer after a successful handshake.
    pub fn transform(&mut self, cleartext: &[u8]) -> ConnectorResult<Vec<u8>> {
        self.require_active()?;
        self.plugin.transform(cleartext)
    }

    /// Returns the encrypted size required to restore a cleartext buffer of `cleartext_len`.
    pub fn restored_input_length(&mut self, cleartext_len: usize) -> ConnectorResult<usize> {
        self.require_active()?;
        self.plugin.restored_input_length(cleartext_len)
    }

    /// Restores an incoming encrypted buffer after a successful handshake.
    pub fn restore(&mut self, ciphertext: &[u8]) -> ConnectorResult<Vec<u8>> {
        self.require_active()?;
        self.plugin.restore(ciphertext)
    }

    fn require_active(&self) -> ConnectorResult<()> {
        if self.active {
            Ok(())
        } else {
            Err(ConnectorError::general(
                "dsm plugin runtime has not completed its handshake",
            ))
        }
    }
}

impl<P: DsmPlugin> Sequence for DsmRuntime<P> {
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize> {
        let (written, next_state) = match mem::replace(&mut self.state, DsmRuntimeState::Complete) {
            DsmRuntimeState::AwaitingUpgrade { upgrade } => (0, DsmRuntimeState::AwaitingUpgrade { upgrade }),
            DsmRuntimeState::AwaitingChallenge {
                sequence,
                reset_password,
            } => {
                if reset_password {
                    self.plugin.set_password(None)?;
                }

                let challenge_length_bytes: [u8; size_of::<u16>()] = input
                    .get(..size_of::<u16>())
                    .ok_or_else(|| ConnectorError::general("invalid dsm challenge length"))?
                    .try_into()
                    .map_err(|_| ConnectorError::general("invalid dsm challenge length"))?;
                let challenge_length = usize::from(u16::from_le_bytes(challenge_length_bytes));
                let challenge_end = size_of::<u16>() + challenge_length;
                let challenge = input
                    .get(size_of::<u16>()..challenge_end)
                    .ok_or_else(|| ConnectorError::general("invalid dsm challenge"))?;
                let passphrase_used = *input
                    .get(challenge_end)
                    .ok_or_else(|| ConnectorError::general("invalid dsm challenge"))?;
                if input.len() != challenge_end + size_of::<u8>() {
                    return Err(ConnectorError::general("invalid dsm challenge"));
                }

                let password = self.password.as_ref().map(|password| password.as_ref().as_bytes());
                let mut accepted = false;
                for _ in 0..MAX_DSM_PASSWORD_ATTEMPTS {
                    match self.plugin.handle_challenge(challenge, sequence)? {
                        DsmChallengeResult::PasswordAccepted => {
                            accepted = true;
                            break;
                        }
                        DsmChallengeResult::PasswordRequired if password.is_some() => {
                            self.plugin.set_password(password)?;
                        }
                        DsmChallengeResult::PasswordRequired => {
                            return Err(ConnectorError::bad_credentials("dsm plugin requires a password"));
                        }
                    }
                }

                if !accepted {
                    return Err(ConnectorError::wrong_password(
                        "dsm plugin rejected the configured password",
                    ));
                }

                let response = self.plugin.response(sequence)?;
                let response_length = u16::try_from(response.data.len())
                    .map_err(|_| ConnectorError::general("dsm plugin response exceeds the u16 wire limit"))?;
                output.write_u16(response_length);
                output.write_slice(&response.data);

                (
                    size_of::<u16>() + response.data.len(),
                    DsmRuntimeState::ActivateCipher {
                        sequence,
                        passphrase_used,
                        expects_challenge: response.expects_challenge,
                    },
                )
            }
            DsmRuntimeState::ActivateCipher {
                sequence,
                passphrase_used,
                expects_challenge,
            } => {
                let password = if passphrase_used != 2 {
                    Some(
                        self.password
                            .as_ref()
                            .map_or(&[][..], |password| password.as_ref().as_bytes()),
                    )
                } else {
                    None
                };
                let password_length = password
                    .map(|password| {
                        u16::try_from(password.len())
                            .map_err(|_| ConnectorError::general("dsm password exceeds the u16 wire limit"))
                    })
                    .transpose()?;

                self.plugin.set_handshake_complete()?;

                let written = if let Some((password, password_length)) = password.zip(password_length) {
                    output.write_u16(password_length);
                    output.write_slice(password);
                    size_of::<u16>() + password.len()
                } else {
                    0
                };

                if expects_challenge {
                    if sequence + 1 == MAX_DSM_CHALLENGES {
                        return Err(ConnectorError::general(
                            "dsm plugin exceeded the maximum challenge exchange count",
                        ));
                    }

                    (
                        written,
                        DsmRuntimeState::AwaitingChallenge {
                            sequence: sequence + 1,
                            reset_password: false,
                        },
                    )
                } else {
                    self.active = true;
                    (written, DsmRuntimeState::Complete)
                }
            }
            DsmRuntimeState::Complete => (0, DsmRuntimeState::Complete),
        };

        self.state = next_state;
        Ok(written)
    }

    fn next_frame_info(&self) -> Option<NextFrameInfo> {
        match &self.state {
            DsmRuntimeState::AwaitingChallenge { .. } => Some(NextFrameInfo::new(
                &find_dsm_challenge_frame_length,
                &DSM_CHALLENGE_HINT,
            )),
            _ => None,
        }
    }

    fn state(&self) -> &dyn State {
        &self.state
    }
}

impl<P: DsmPlugin> SecurityHandshake<SecurityType> for DsmRuntime<P> {
    fn security_type(&self) -> SecurityType {
        self.security_type
    }

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        if let DsmRuntimeState::AwaitingUpgrade { upgrade } = &mut self.state {
            upgrade.take()
        } else {
            None
        }
    }

    fn mark_transport_as_upgraded(&mut self) {
        if matches!(self.state, DsmRuntimeState::AwaitingUpgrade { .. }) {
            if self.security_type == SecurityType::DSM_PLUGIN_OLD {
                self.active = true;
                self.state = DsmRuntimeState::Complete;
            } else {
                self.state = DsmRuntimeState::AwaitingChallenge {
                    sequence: 0,
                    reset_password: true,
                };
            }
        }
    }

    fn skips_security_result(&self) -> bool {
        self.security_type == SecurityType::DSM_PLUGIN_OLD
    }
}

use alloc::boxed::Box;
use alloc::vec::Vec;
use core::any::Any;
use core::fmt::Debug;

use ironvnc_core::{Secret, SecurityType};

use crate::Sequence;

pub const AES128_KEY_LEN: usize = 128 / 8;

pub trait TransportUpgradeTypeContext: Any {}

/// A server's RSA public key, surfaced during a security handshake that exchanges one — currently
/// RSA-AES (RA2) — so the client can verify/pin it before the handshake continues. See
/// [`SecurityHandshake::pending_server_key`].
///
/// Both components are big-endian and minimally encoded (no leading zero bytes), i.e. the canonical
/// form — e.g. a typical exponent is `01 00 01`, not padded to the modulus width.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct ServerRsaPublicKey {
    pub modulus: Vec<u8>,
    pub public_exponent: Vec<u8>,
}

pub trait TransportUpgrade: Send + Sync + Debug {
    fn security_type(&self) -> SecurityType;

    /// Takes the transport-upgrade context out of the upgrade type. Consuming by design: the
    /// context of an encrypting transport (e.g. RSA-AES) carries live nonce counters, so it must be
    /// handed out exactly once — a second call returns `None`.
    fn context(&mut self) -> Option<Box<dyn TransportUpgradeTypeContext>> {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum AuthenticatedData {
    ArdSessionKey(Secret<[u8; AES128_KEY_LEN]>),
}

pub trait SecurityHandshake<T>: Sequence + Debug {
    fn security_type(&self) -> T;

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        None
    }

    fn mark_transport_as_upgraded(&mut self) {}

    /// Whether the server sends `ServerInit` immediately after the transport upgrade instead of an
    /// RFB `SecurityResult`.
    ///
    /// UltraVNC's legacy DSM security type (114) has this behavior. New security handshakes should
    /// normally use the default so authentication failures remain visible to the connector.
    fn skips_security_result(&self) -> bool {
        false
    }

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        None
    }

    /// Returns the server's RSA public key when the handshake has received it and is **paused**
    /// awaiting the client's approval before continuing (opt-in; see
    /// `GenericAuthIdentity::verify_server_key`). Returns `None` for handshakes that don't exchange
    /// an RSA key, or when not paused. While this returns `Some`, the driver must not `step` the
    /// connector further until it has either called [`SecurityHandshake::approve_server_key`] or
    /// abandoned the connection.
    fn pending_server_key(&self) -> Option<ServerRsaPublicKey> {
        None
    }

    /// Approves the server key currently reported by [`SecurityHandshake::pending_server_key`],
    /// releasing the pause so the next `step` continues the handshake. No-op if the handshake is
    /// not paused on key approval.
    fn approve_server_key(&mut self) {}
}

use crate::{Decode, Encode, FindLength, GetHint, GetName};

/// Marker trait indicating that the implementation of [`Encode`] and [`Decode`] will produce,
/// respectively consume, a fully encoded PDU frame which may be sent to or received from the peer,
/// as-is.
///
/// This is opposed to sub-structures which are merely intended to be _part_ of a PDU, but
/// which would be improper to send on the wire directly.
pub trait Pdu {}

/// Marker for PDUs produced by client and sent to the server.
pub trait ClientPdu: Pdu {}

/// Marker for PDUs produced by server and sent to the client.
pub trait ServerPdu: Pdu {}

/// Bound used by other traits when a context struct is required.
pub trait NeedsContext {
    /// Required context.
    type Context<'ctx>;
}

/// Specifies message type by an `u8` value.
pub trait TypeTag {
    /// `u8` representation of a message type.
    const MESSAGE_TYPE: u8;
}

/// Sanity trait check for well defined PDUs
///
/// Most PDUs should implement this trait automatically to be considered well defined.
/// Notable exceptions are PDUs requiring additional context.
pub trait WellDefinedPdu<'de>: Pdu + Decode<'de> + Encode + FindLength + GetHint + GetName {}

impl<'de, T> WellDefinedPdu<'de> for T where T: Pdu + Decode<'de> + Encode + FindLength + GetHint + GetName {}

//! Server to Client messages
//!
//! This crate only provides mandatory server message types:
//!
//! - FramebufferUpdate
//! - SetColourMapEntries
//! - Bell
//! - ServerCutText
//!
//! Extensions may be provided by other crates by implementing the `ServerMessage` trait.

// TODO: same approach as client (ServerMessage trait, MandatoryServerMessage enum wrapper, etc)

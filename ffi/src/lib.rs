#![allow(clippy::unnecessary_box_returns)] // Diplomat requires returning Boxed types
#![allow(clippy::should_implement_trait)] // Implementing extra traits is not useful for FFI
#![allow(clippy::needless_lifetimes)] // Diplomat requires lifetimes to be specified even if they can be elided in regular Rust code

pub mod connector;
pub mod core;
pub mod error;
pub mod graphics;
pub mod input;
pub mod iron_security_selector;
pub mod log;
pub mod macros;
pub mod rfc6143_pdu;
pub mod session;
pub mod utils;

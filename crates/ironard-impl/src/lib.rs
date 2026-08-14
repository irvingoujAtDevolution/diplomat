#![cfg_attr(doc, doc = include_str!("../README.md"))]

mod session;
pub use self::session::*;

mod input_event;

mod cursor;

mod graphics;
pub use self::graphics::*;

mod encryption;
mod security_handshake;

pub use self::encryption::ArdEncryptionContext;
pub use self::security_handshake::*;

pub const AES128_KEY_LEN: usize = 16;

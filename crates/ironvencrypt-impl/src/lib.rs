#![cfg_attr(doc, doc = include_str!("../README.md"))]

extern crate alloc;

mod security_handshake;
pub use security_handshake::*;

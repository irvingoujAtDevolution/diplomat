#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
#[macro_use]
extern crate ironvnc_core;
extern crate core;

pub mod client;
pub mod clipboard;
pub mod encoding;
pub mod handshake;
pub mod initialisation;
pub mod security;
pub mod server;

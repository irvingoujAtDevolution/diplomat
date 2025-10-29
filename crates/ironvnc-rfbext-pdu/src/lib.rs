#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod client;
pub mod clipboard;
pub mod continuous_updates;
pub mod copy_rect;
pub mod desktop_name;
pub mod encoding;
pub mod fence;
pub mod last_rect;
pub mod screen;
pub mod server;

#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

pub mod client_messages;
pub mod server_messages;

const VMRC_MESSAGE_TYPE: u8 = 127;

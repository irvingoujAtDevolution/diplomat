#![doc = include_str!("../README.md")]

// Silence the unused_crate_dependencies lint.
use {rand_chacha as _, tracing_subscriber as _};

#[macro_use]
extern crate tracing;

pub mod certificate_verification;
pub mod chat;
pub mod cli;
pub mod file_transfer;
pub mod file_transfer_ui;
pub mod idrac_https_client;
pub mod select_display;
pub mod session;
pub mod vmrc_https_client;
pub mod vnc_ui_event_handler;

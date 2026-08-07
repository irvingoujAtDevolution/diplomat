#![cfg_attr(doc, doc = include_str!("../README.md"))]

// Silence the unused_crate_dependencies lint.
use rand as _;
use tracing_subscriber as _;

mod ard_avc;
pub mod certificate_verification;
pub mod chat;
pub mod cli;
mod dump;
pub mod file_transfer;
pub mod file_transfer_ui;
pub mod idrac_https_client;
mod manifest;
pub mod select_display;
pub mod session;
pub mod vmrc_https_client;
pub mod vnc_ui_event_handler;

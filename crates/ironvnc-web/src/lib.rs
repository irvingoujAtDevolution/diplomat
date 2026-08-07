#![cfg_attr(doc, doc = include_str!("../README.md"))]

// Silence the unused_crate_dependencies lint
// These crates are added just to enable additional WASM features.
use chrono as _;
use getrandom as _;
use getrandomv03 as _;
use ring as _;
use rustls_pki_types as _;
use time as _;
use tracing::debug;
use uuid as _;

use crate::clipboard::{ClipboardData, ClipboardItem};

#[cfg(feature = "bench")]
mod bench;
mod canvas;
mod clipboard;
mod cursor;
mod error;
mod input;
mod session;

struct Api;

impl iron_remote_desktop::RemoteDesktopApi for Api {
    type Session = session::Session;
    type SessionBuilder = session::SessionBuilder;
    type SessionTerminationInfo = session::SessionTerminationInfo;
    type DeviceEvent = input::DeviceEvent;
    type InputTransaction = input::InputTransaction;
    type ClipboardData = ClipboardData;
    type ClipboardItem = ClipboardItem;
    type Error = error::IronError;

    fn post_setup() {
        debug!("IronVNC is ready");
    }
}

mod wasm_bridge {
    iron_remote_desktop::make_bridge!(crate::Api);
}

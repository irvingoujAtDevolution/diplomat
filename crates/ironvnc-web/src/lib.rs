#![doc = include_str!("../README.md")]
#![allow(clippy::new_without_default)] // Default trait can’t be used by wasm consumer anyway

// Silence the unused_crate_dependencies lint
// These crates are added just to enable additional WASM features.
use {chrono as _, getrandom as _, ring as _, rustls_pki_types as _, time as _};

#[macro_use]
extern crate tracing;

use crate::clipboard::{ClipboardData, ClipboardItem};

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

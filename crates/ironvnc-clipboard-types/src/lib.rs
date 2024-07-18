#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

// TODO(Alex): this module needs documentation

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum ExtendedClipboard {
    Capabilities {
        formats: BTreeMap<ClipboardFormat, u32>,
        actions: Vec<Action>,
    },
    Request {
        formats: Vec<ClipboardFormat>,
    },
    Peek,
    Notify {
        formats: Vec<ClipboardFormat>,
    },
    Provide {
        data: Vec<u8>,
        formats: Vec<ClipboardFormat>,
    },
}

#[derive(Debug, PartialEq, Clone, Eq)]
pub enum Clipboard {
    Rfc6143 { text: String },
    Extended(ExtendedClipboard),
}

impl Clipboard {
    pub fn new_text(text: String) -> Self {
        Self::Rfc6143 { text }
    }
}

impl Clipboard {
    pub fn extended_capabilities(actions: Vec<Action>, formats: BTreeMap<ClipboardFormat, u32>) -> Self {
        Self::Extended(ExtendedClipboard::Capabilities { actions, formats })
    }

    pub fn extended_request(formats: Vec<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Request { formats })
    }

    pub fn extended_peek() -> Self {
        Self::Extended(ExtendedClipboard::Peek)
    }

    pub fn extended_notify(formats: Vec<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Notify { formats })
    }

    pub fn extended_provide(data: Vec<u8>, formats: Vec<ClipboardFormat>) -> Self {
        Self::Extended(ExtendedClipboard::Provide { data, formats })
    }
}

#[derive(Debug, PartialEq, Ord, PartialOrd, Eq, Copy, Clone)]
pub enum ClipboardFormat {
    Text,
    RTF,
    HTML,
    DIB,
    FILES,
}

#[derive(Debug, PartialEq, Ord, PartialOrd, Eq, Copy, Clone)]
pub enum Action {
    Capabilities,
    Request,
    Peek,
    Notify,
    Provide,
}

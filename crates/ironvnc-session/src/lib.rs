#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::boxed::Box;

use ironvnc_input::MouseButton;
use ironvnc_pdu::client::MouseButtonMask;
use ironvnc_pdu::handshake::ProtocolVersion;

// -- Special cases for various RFB implementations -- //

pub fn make_rfb_impl(version: ProtocolVersion) -> Box<dyn RfbImpl> {
    match version {
        ProtocolVersion::V3_3 => Box::new(Rfb33Impl),
        ProtocolVersion::V3_7 => Box::new(Rfb37Impl),
        ProtocolVersion::V3_8 => Box::new(Rfb38Impl),
        ProtocolVersion::V_ARD => Box::new(ArdImpl),
        ProtocolVersion::V_REALVNC => Box::new(RealVncImpl),
        _ => Box::new(Rfb38Impl),
    }
}

pub trait RfbImpl {
    fn button_to_mask(&self, button: MouseButton) -> Option<MouseButtonMask> {
        match button {
            MouseButton::Left => Some(MouseButtonMask::LEFT),
            MouseButton::Middle => Some(MouseButtonMask::MIDDLE),
            MouseButton::Right => Some(MouseButtonMask::RIGHT),
            MouseButton::X1 | MouseButton::X2 => None,
        }
    }
}

struct Rfb33Impl;

impl RfbImpl for Rfb33Impl {}

struct Rfb37Impl;

impl RfbImpl for Rfb37Impl {}

struct Rfb38Impl;

impl RfbImpl for Rfb38Impl {}

struct RealVncImpl;

impl RfbImpl for RealVncImpl {}

struct ArdImpl;

impl RfbImpl for ArdImpl {
    fn button_to_mask(&self, button: MouseButton) -> Option<MouseButtonMask> {
        // For some reason, ARD is not using the same button IDs as standard RFB protocol.
        // Right button is swapped with middle button.
        match button {
            MouseButton::Left => Some(MouseButtonMask::LEFT),
            MouseButton::Middle => Some(MouseButtonMask::RIGHT),
            MouseButton::Right => Some(MouseButtonMask::MIDDLE),
            MouseButton::X1 | MouseButton::X2 => None,
        }
    }
}

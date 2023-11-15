#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

use alloc::boxed::Box;
use core::any::Any;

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

    fn as_any(&self) -> &dyn Any;
}

struct Rfb33Impl;

impl RfbImpl for Rfb33Impl {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Rfb37Impl;

impl RfbImpl for Rfb37Impl {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct Rfb38Impl;

impl RfbImpl for Rfb38Impl {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

struct RealVncImpl;

impl RfbImpl for RealVncImpl {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

pub fn is_ard(rfb_impl: &dyn RfbImpl) -> bool {
    rfb_impl.as_any().is::<ArdImpl>()
}

struct ArdImpl;

impl RfbImpl for ArdImpl {
    fn button_to_mask(&self, button: MouseButton) -> Option<MouseButtonMask> {
        match button {
            MouseButton::Left => Some(MouseButtonMask::ARD_LEFT),
            MouseButton::Middle => Some(MouseButtonMask::ARD_MIDDLE),
            MouseButton::Right => Some(MouseButtonMask::ARD_RIGHT),
            MouseButton::X1 | MouseButton::X2 => None,
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

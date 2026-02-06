#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
extern crate core;

#[macro_use]
mod macros;

mod client;
pub use client::*;

mod security_handshake;
pub use security_handshake::*;

mod initialization;

use alloc::format;
use core::any::Any;
use core::fmt;
use core::fmt::Debug;

pub use initialization::*;
use ironvnc_core::{Hint, VncString, WriteBuf};

pub trait State: Send + Sync + Debug {
    fn name(&self) -> &'static str;
    fn is_terminal(&self) -> bool;
    fn as_any(&self) -> &dyn Any;
}

pub fn state_downcast<T: State + Any>(state: &dyn State) -> Option<&T> {
    state.as_any().downcast_ref()
}

pub fn state_is<T: State + Any>(state: &dyn State) -> bool {
    state.as_any().is::<T>()
}

impl State for () {
    fn name(&self) -> &'static str {
        "()"
    }

    fn is_terminal(&self) -> bool {
        true
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

type FnFindLength = dyn Fn(&[u8]) -> Result<Option<usize>, ironvnc_core::Error>;

#[derive(Clone, Copy)]
pub struct NextFrameInfo {
    find_length_fn: &'static FnFindLength,
    hint: &'static dyn Hint,
}

impl NextFrameInfo {
    pub fn new<F: Fn(&[u8]) -> Result<Option<usize>, ironvnc_core::Error>>(
        find_length_fn: &'static F,
        hint: &'static dyn Hint,
    ) -> Self {
        Self { find_length_fn, hint }
    }

    /// # Errors
    ///
    /// Returns an error if `self.find_length_fn` fails to find the length (e.g., the data is malformed).
    pub fn frame_length(&self, bytes: &[u8]) -> Result<Option<usize>, ironvnc_core::Error> {
        (self.find_length_fn)(bytes)
    }

    pub fn hint(&self) -> &'static dyn Hint {
        self.hint
    }
}

pub trait Sequence: Send + Sync {
    /// Performs a single step. Returns the number of bytes written into the `output` buffer.
    ///
    /// # Errors
    ///
    /// Returns an error if the step fails (e.g., malformed input or too small output buffer).
    fn step(&mut self, input: &[u8], output: &mut WriteBuf) -> ConnectorResult<usize>;

    /// Peeks at next frame bytes and returns information about it.
    fn next_frame_info(&self) -> Option<NextFrameInfo>;

    /// Returns the current state of the sequence.
    fn state(&self) -> &dyn State;
}

pub type ConnectorResult<T> = Result<T, ConnectorError>;

pub type ConnectorError = ironrdp_error::Error<ConnectorErrorKind>;

#[derive(Debug)]
pub enum ConnectorErrorKind {
    Payload(ironvnc_core::Error),
    Reason(VncString),
    BadCredentials,
    LogonFailure(Option<VncString>),
    WrongPassword(Option<VncString>),
    General,
}

pub trait ConnectorErrorExt {
    fn payload(error: ironvnc_core::Error) -> Self;
    fn general(context: &'static str) -> Self;
    fn reason(context: &'static str, reason: impl Into<VncString>) -> Self;
    fn bad_credentials(context: &'static str) -> Self;
    fn logon_failure(context: &'static str) -> Self;
    fn logon_failure_with_reason(context: &'static str, reason: impl Into<VncString>) -> Self;
    fn wrong_password(context: &'static str) -> Self;
    fn from_server_authentication_failure_reason(context: &'static str, reason: impl Into<VncString>) -> Self;
}

impl fmt::Display for ConnectorErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self {
            ConnectorErrorKind::Payload(_) => write!(f, "payload error"),
            ConnectorErrorKind::Reason(description) => write!(f, "reason: {description}"),
            ConnectorErrorKind::BadCredentials => write!(f, "bad credentials"),
            ConnectorErrorKind::LogonFailure(Some(description)) => write!(f, "logon failure: {description}"),
            ConnectorErrorKind::LogonFailure(None) => write!(f, "logon failure"),
            ConnectorErrorKind::General => write!(f, "general error"),
            ConnectorErrorKind::WrongPassword(Some(description)) => write!(f, "wrong password: {description}"),
            ConnectorErrorKind::WrongPassword(None) => write!(f, "wrong password"),
        }
    }
}

#[cfg(feature = "std")]
impl core::error::Error for ConnectorErrorKind {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match &self {
            ConnectorErrorKind::Payload(e) => Some(e),
            ConnectorErrorKind::Reason(_) => None,
            ConnectorErrorKind::BadCredentials => None,
            ConnectorErrorKind::LogonFailure(_) => None,
            ConnectorErrorKind::General => None,
            ConnectorErrorKind::WrongPassword(_) => None,
        }
    }
}

#[cfg(feature = "std")]
impl From<ConnectorErrorKind> for std::io::Error {
    fn from(error: ConnectorErrorKind) -> Self {
        std::io::Error::other(error)
    }
}

impl ConnectorErrorExt for ConnectorError {
    fn payload(error: ironvnc_core::Error) -> Self {
        Self::new("payload error", ConnectorErrorKind::Payload(error))
    }

    fn general(context: &'static str) -> Self {
        Self::new(context, ConnectorErrorKind::General)
    }

    fn reason(context: &'static str, reason: impl Into<VncString>) -> Self {
        Self::new(context, ConnectorErrorKind::Reason(reason.into()))
    }

    fn bad_credentials(context: &'static str) -> Self {
        Self::new(context, ConnectorErrorKind::BadCredentials)
    }

    fn logon_failure(context: &'static str) -> Self {
        Self::new(context, ConnectorErrorKind::LogonFailure(None))
    }

    fn logon_failure_with_reason(context: &'static str, reason: impl Into<VncString>) -> Self {
        Self::new(context, ConnectorErrorKind::LogonFailure(Some(reason.into())))
    }

    fn wrong_password(context: &'static str) -> Self {
        Self::new(context, ConnectorErrorKind::WrongPassword(None))
    }

    fn from_server_authentication_failure_reason(context: &'static str, reason: impl Into<VncString>) -> Self {
        let reason = reason.into();
        let err_msg = format!("{reason}").to_lowercase();
        let mut err = Self::logon_failure(context);

        if err_msg.contains("authentication rejected") | err_msg.contains("authentication failed") {
            err.kind = ConnectorErrorKind::WrongPassword(Some(reason));
        } else {
            err.kind = ConnectorErrorKind::LogonFailure(Some(reason))
        }

        err
    }
}

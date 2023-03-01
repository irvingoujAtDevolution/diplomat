#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
#[macro_use]
extern crate tracing;

#[macro_use]
mod macros;

pub mod client;

use alloc::boxed::Box;
use core::fmt;

use bytes::{Bytes, BytesMut};
use ironvnc_pdu::string::VncString;
use ironvnc_pdu::PduHint;

pub trait State: Send + Sync + core::fmt::Debug + core::any::Any {
    fn name(&self) -> &'static str;
    fn is_terminal(&self) -> bool;
    fn boxed_clone(&self) -> Box<dyn State>;
}

impl State for () {
    fn name(&self) -> &'static str {
        "()"
    }

    fn is_terminal(&self) -> bool {
        true
    }

    fn boxed_clone(&self) -> Box<dyn State> {
        Box::new(())
    }
}

impl Clone for Box<dyn State> {
    fn clone(&self) -> Self {
        self.boxed_clone()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum NextFrameInfo {
    KnownLength { len: usize, hint: &'static dyn PduHint },
    UnknownLength { hint: &'static dyn PduHint },
    Unexpected,
}

impl NextFrameInfo {
    pub fn expected(len: Option<usize>, hint: &'static dyn PduHint) -> Self {
        match len {
            Some(len) => Self::KnownLength { len, hint },
            None => Self::UnknownLength { hint },
        }
    }

    pub fn length(self) -> Option<usize> {
        if let Self::KnownLength { len, .. } = self {
            Some(len)
        } else {
            None
        }
    }

    pub fn hint(self) -> Option<&'static dyn PduHint> {
        match self {
            NextFrameInfo::KnownLength { hint, .. } => Some(hint),
            NextFrameInfo::UnknownLength { hint } => Some(hint),
            NextFrameInfo::Unexpected => None,
        }
    }
}

pub trait StateMachine: Send + Sync {
    fn step(&mut self, input: Bytes, output: &mut BytesMut) -> Result<(), Error>;
    fn next_frame_info(&self, bytes: &[u8]) -> NextFrameInfo;
    fn state(&self) -> &dyn State;
}

static_assertions::assert_obj_safe!(StateMachine);

#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Error {
    pub context: &'static str,
    pub state: Option<Box<dyn State>>,
    pub source: Option<ironvnc_pdu::Error>,
    pub reason: Option<VncString>,
}

impl Error {
    pub fn new(context: &'static str) -> Self {
        Self {
            context,
            state: None,
            source: None,
            reason: None,
        }
    }

    pub fn with_state(mut self, state: &dyn State) -> Self {
        self.state = Some(state.boxed_clone());
        self
    }

    pub fn with_source(mut self, source: ironvnc_pdu::Error) -> Self {
        self.source = Some(source);
        self
    }

    pub fn with_reason(mut self, reason: VncString) -> Self {
        self.reason = Some(reason);
        self
    }
}

#[cfg(feature = "std")]
impl std::error::Error for Error {}

#[cfg(feature = "std")]
impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        std::io::Error::new(std::io::ErrorKind::Other, error)
    }
}

impl From<ironvnc_pdu::Error> for Error {
    fn from(value: ironvnc_pdu::Error) -> Self {
        Self {
            context: "invalid payload",
            state: None,
            source: Some(value),
            reason: None,
        }
    }
}

// begin-no-coverage //
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(state) = &self.state {
            write!(f, "({}) ", state.name())?;
        }

        write!(f, "{}", self.context)?;

        if let Some(source) = &self.source {
            write!(f, " [source: {source}]")?;
        }

        Ok(())
    }
}
// end-no-coverage //

pub trait SessionResultExt {
    fn with_context(self, context: &'static str) -> Self;
    fn with_state(self, state: &dyn State) -> Self;
}

impl<T> SessionResultExt for Result<T, Error> {
    fn with_context(self, context: &'static str) -> Self {
        self.map_err(|mut e| {
            e.context = context;
            e
        })
    }

    fn with_state(self, state: &dyn State) -> Self {
        self.map_err(|e| e.with_state(state))
    }
}

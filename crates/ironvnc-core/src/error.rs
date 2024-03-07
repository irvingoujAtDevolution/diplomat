use core::fmt;

use crate::VncString;

// TODO(@CBenoit): consider `ironrdp_error` crate and expose a more domain-specific "kind" enum per module
#[derive(Debug, Clone)]
pub enum Error {
    NotEnoughBytes {
        name: &'static str,
        received: usize,
        expected: usize,
    },
    InvalidMessage {
        name: &'static str,
        field: &'static str,
        reason: &'static str,
    },
    UnexpectedMessageType {
        name: &'static str,
        got: u8,
    },
    Other {
        context: ErrorContext,
    },
}

// begin-no-coverage //
#[cfg(feature = "std")]
impl std::error::Error for Error {}

#[cfg(feature = "std")]
impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        std::io::Error::new(std::io::ErrorKind::Other, error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotEnoughBytes {
                name,
                received,
                expected,
            } => write!(
                f,
                "not enough bytes provided to decode {name}: received {received} bytes, expected {expected} bytes"
            ),
            Error::InvalidMessage { name, field, reason } => {
                write!(f, "invalid `{field}` in {name}: {reason}")
            }
            Error::UnexpectedMessageType { name, got } => {
                write!(f, "invalid message type ({got}) for {name}")
            }
            Error::Other { context } => {
                write!(f, "other: {}", context.context)?;
                if let Some(reason) = &context.reason {
                    write!(f, ": {reason}")?;
                }

                Ok(())
            }
        }
    }
}
// end-no-coverage //

#[derive(Debug, Clone)]
pub struct ErrorContext {
    context: &'static str,
    reason: Option<VncString>,
}

// begin-no-coverage //
impl ErrorContext {
    pub fn new(context: &'static str) -> Self {
        Self { context, reason: None }
    }

    pub fn with_reason<T: Into<VncString>>(mut self, reason: T) -> Self {
        self.reason = Some(reason.into());

        self
    }

    pub fn context(&self) -> &str {
        self.context
    }
}
// end-no-coverage //

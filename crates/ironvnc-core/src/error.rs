use core::fmt;

use crate::VncString;

// TODO(@CBenoit): consider `ironrdp_error` crate and expose a more domain-specific "kind" enum per module
/// Defines various error conditions that can occur during message processing.
#[derive(Debug, Clone)]
pub enum Error {
    /// Received message data was insufficient to meet the expected size.
    NotEnoughBytes {
        /// The message name.
        name: &'static str,
        /// Received amount.
        received: usize,
        /// Expected amount.
        expected: usize,
    },
    /// Message was invalid due to an issue with a specific field (field) within the message.
    InvalidMessage {
        /// The message name.
        name: &'static str,
        /// Message field.
        field: &'static str,
        /// More info about the problem.
        reason: &'static str,
    },
    /// Received message type doesn't match the expected type.
    UnexpectedMessageType {
        /// Expected message name.
        name: &'static str,
        /// Received message type.
        got: u8,
    },
    /// A message field exceeds the maximum allowed size.
    FieldTooBig {
        /// The message name.
        name: &'static str,
        /// The message field.
        field: &'static str,
    },
    /// Catch-all variant for handling unforeseen errors.
    Other {
        /// More context about the problem.
        context: ErrorContext,
    },
}

// begin-no-coverage //
impl core::error::Error for Error {}

#[cfg(feature = "std")]
impl From<Error> for std::io::Error {
    fn from(error: Error) -> Self {
        std::io::Error::other(error)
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
            Error::FieldTooBig { name, field } => {
                write!(f, "{field} of {name} is too big")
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

/// Provides additional context for errors.
#[derive(Debug, Clone)]
pub struct ErrorContext {
    /// Describes the general error category.
    context: &'static str,
    /// More specific details about the error.
    reason: Option<VncString>,
}

// begin-no-coverage //
impl ErrorContext {
    /// Creates new ErrorContext from 'str'.
    pub fn new(context: &'static str) -> Self {
        Self { context, reason: None }
    }

    /// Provides more details about the error.
    #[must_use]
    pub fn with_reason<T: Into<VncString>>(mut self, reason: T) -> Self {
        self.reason = Some(reason.into());

        self
    }

    /// Gets the context of an error.
    pub fn context(&self) -> &str {
        self.context
    }
}
// end-no-coverage //

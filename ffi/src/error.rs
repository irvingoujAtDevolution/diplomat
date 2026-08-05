#![allow(clippy::return_self_not_must_use)]
use core::fmt::Display;

use ffi::IronVncErrorKind;

impl<T> From<T> for Box<ffi::IronVncError>
where
    T: Into<IronVncErrorKind> + ToString,
{
    fn from(value: T) -> Self {
        let repr = value.to_string();
        let kind = value.into();
        Box::new(ffi::IronVncError(IronVncErrorInner { repr, kind }))
    }
}

impl From<anyhow::Error> for Box<ffi::IronVncError> {
    fn from(error: anyhow::Error) -> Self {
        let repr = format!("{error:#}");
        let kind = IronVncErrorKind::Generic;
        Box::new(ffi::IronVncError(IronVncErrorInner { repr, kind }))
    }
}

impl From<ironvnc::core::Error> for Box<ffi::IronVncError> {
    fn from(error: ironvnc::core::Error) -> Self {
        let res = match error {
            ironvnc::core::Error::NotEnoughBytes { .. } => IronVncErrorKind::NotEnoughBytes,
            ironvnc::core::Error::InvalidMessage { .. } => IronVncErrorKind::InvalidMessage,
            ironvnc::core::Error::UnexpectedMessageType { .. } => IronVncErrorKind::UnexpectedMessageType,
            ironvnc::core::Error::FieldTooBig { .. } => IronVncErrorKind::FieldTooBig,
            ironvnc::core::Error::Other { .. } => IronVncErrorKind::Generic,
        };

        Box::new(ffi::IronVncError(IronVncErrorInner {
            repr: error.to_string(),
            kind: res,
        }))
    }
}

impl From<ironvnc::connector::ConnectorError> for Box<ffi::IronVncError> {
    fn from(value: ironvnc::connector::ConnectorError) -> Self {
        let repr = value.report().to_string();

        let kind = match value.kind() {
            ironvnc::connector::ConnectorErrorKind::Payload(err) => return err.clone().into(),
            ironvnc::connector::ConnectorErrorKind::BadCredentials => IronVncErrorKind::ConnectorError,
            ironvnc::connector::ConnectorErrorKind::LogonFailure(_) => IronVncErrorKind::ConnectorError,
            ironvnc::connector::ConnectorErrorKind::WrongPassword(_) => IronVncErrorKind::ConnectorError,
            ironvnc::connector::ConnectorErrorKind::Reason(_) => IronVncErrorKind::Generic,
            ironvnc::connector::ConnectorErrorKind::General => IronVncErrorKind::Generic,
        };

        Box::new(ffi::IronVncError(IronVncErrorInner { repr, kind }))
    }
}

struct IronVncErrorInner {
    repr: String,
    kind: IronVncErrorKind,
}

#[diplomat::bridge]
pub mod ffi {
    use core::fmt::Write as _;

    use diplomat_runtime::DiplomatWrite;

    #[derive(Debug, thiserror::Error)]
    pub enum IronVncErrorKind {
        #[error("Generic error")]
        Generic,
        #[error("Value consumed")]
        Consumed,
        #[error("Incorrect enum type")]
        IncorrectEnumType,
        #[error("Not enough bytes read")]
        NotEnoughBytes,
        #[error("invalid message")]
        InvalidMessage,
        #[error("field too big")]
        FieldTooBig,
        #[error("Invalid message type")]
        UnexpectedMessageType,
        #[error("connector error")]
        ConnectorError,
        #[error("Buffer too small")]
        BufferTooSmall,
        #[error("Region outside of bounds")]
        OutOfBounds,
        #[error("Unknown Keyboard key")]
        UnknownKeyboardKey,
    }

    /// Stringified Picky error along with an error kind.
    #[diplomat::opaque]
    pub struct IronVncError(pub(super) super::IronVncErrorInner);

    impl IronVncError {
        /// Returns the error as a string.
        pub fn to_display(&self, writeable: &mut DiplomatWrite) {
            let _ = write!(writeable, "{}", self.0.repr);
            writeable.flush();
        }

        /// Returns the error kind.
        #[diplomat::attr(auto, getter = "kind")]
        pub fn get_kind(&self) -> IronVncErrorKind {
            self.0.kind
        }
    }
}

#[derive(Debug)]
pub struct ValueConsumedError {
    item: String,
    reason: Option<String>,
}

impl ValueConsumedError {
    pub fn for_item(item: &str) -> ValueConsumedError {
        ValueConsumedError {
            item: item.to_owned(),
            reason: None,
        }
    }

    pub fn reason(mut self, reason: &str) -> ValueConsumedError {
        self.reason = Some(reason.to_owned());
        self
    }
}

impl Display for ValueConsumedError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Some(reason) = &self.reason {
            write!(f, "{}: {}", self.item, reason)
        } else {
            write!(f, "{}: is consumed or never constructed", self.item)
        }
    }
}

impl From<ValueConsumedError> for IronVncErrorKind {
    fn from(_val: ValueConsumedError) -> Self {
        IronVncErrorKind::Consumed
    }
}

pub struct IncorrectEnumTypeError {
    expected: &'static str,
    enum_name: &'static str,
}

impl IncorrectEnumTypeError {
    pub fn on_variant(variant: &'static str) -> IncorrectEnumTypeErrorBuilder {
        IncorrectEnumTypeErrorBuilder { expected: variant }
    }
}

pub struct IncorrectEnumTypeErrorBuilder {
    expected: &'static str,
}

impl IncorrectEnumTypeErrorBuilder {
    pub fn of_enum(self, enum_name: &'static str) -> IncorrectEnumTypeError {
        IncorrectEnumTypeError {
            expected: self.expected,
            enum_name,
        }
    }
}

impl Display for IncorrectEnumTypeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "expected enum variable {}, of enum {}",
            self.expected, self.enum_name
        )
    }
}

impl From<IncorrectEnumTypeError> for IronVncErrorKind {
    fn from(_val: IncorrectEnumTypeError) -> Self {
        IronVncErrorKind::IncorrectEnumType
    }
}

pub struct WrongOSError {
    expected: &'static str,
    custom_message: Option<String>,
}

impl WrongOSError {
    pub fn expected_platform(expected: &'static str) -> WrongOSError {
        WrongOSError {
            expected,
            custom_message: None,
        }
    }

    pub fn with_custom_message(mut self, message: &str) -> WrongOSError {
        self.custom_message = Some(message.to_owned());
        self
    }
}

impl Display for WrongOSError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if let Some(custom_message) = &self.custom_message {
            write!(f, "{custom_message}")?;
        }
        write!(f, "expected platform {}", self.expected)
    }
}

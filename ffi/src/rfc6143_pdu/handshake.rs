#[diplomat::bridge]
pub mod ffi {

    use ironvnc::core::Decode as _;

    use crate::error::ffi::{IronVncError, IronVncErrorKind};

    #[diplomat::opaque]
    pub struct SecurityListV37<'a>(pub ironvnc::rfc6143_pdu::handshake::SecurityListV37<'a>);

    impl<'a> SecurityListV37<'a> {
        pub fn decode(data: &'a [u8]) -> Result<Box<SecurityListV37<'a>>, Box<IronVncError>> {
            Ok(ironvnc::rfc6143_pdu::handshake::SecurityListV37::decode(data)
                .map(SecurityListV37)
                .map(Box::new)?)
        }

        #[diplomat::attr(auto, getter = "enum_type")]
        pub fn get_enum_type(&self) -> SecurityListV37Enum {
            match self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityListV37::Success { .. } => SecurityListV37Enum::Success,
                ironvnc::rfc6143_pdu::handshake::SecurityListV37::Failure { .. } => SecurityListV37Enum::Failure,
            }
        }

        #[diplomat::attr(auto, getter = "success")]
        pub fn get_success(&self) -> Result<Box<SecurityListV37Success>, Box<IronVncError>> {
            match &self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityListV37::Success { security_types } => {
                    Ok(Box::new(SecurityListV37Success {
                        security_types: security_types.clone(),
                    }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "failure")]
        pub fn get_failure(&'a self) -> Result<Box<SecurityListV37Failure<'a>>, Box<IronVncError>> {
            match &self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityListV37::Failure { reason } => {
                    Ok(Box::new(SecurityListV37Failure { reason: reason.clone() }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }

    pub enum SecurityListV37Enum {
        Success,
        Failure,
    }

    #[diplomat::opaque]
    pub struct SecurityListV37Success {
        pub security_types: Vec<ironvnc::core::SecurityType>,
    }

    #[diplomat::opaque]
    pub struct SecurityListV37Failure<'a> {
        pub reason: ironvnc::core::VncStr<'a>,
    }

    #[diplomat::opaque]
    pub struct SecurityChoiceV33<'a>(pub ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33<'a>);

    impl<'a> SecurityChoiceV33<'a> {
        pub fn decode(data: &'a [u8]) -> Result<Box<SecurityChoiceV33<'a>>, Box<IronVncError>> {
            Ok(ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33::decode(data)
                .map(SecurityChoiceV33)
                .map(Box::new)?)
        }

        #[diplomat::attr(auto, getter = "enum_type")]
        pub fn get_enum_type(&self) -> SecurityChoiceV33Enum {
            match self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33::Success { .. } => SecurityChoiceV33Enum::Success,
                ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33::Failure { .. } => SecurityChoiceV33Enum::Failure,
            }
        }

        #[diplomat::attr(auto, getter = "success")]
        pub fn get_success(&self) -> Result<Box<SecurityChoiceV33Success>, Box<IronVncError>> {
            match &self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33::Success { security_type } => {
                    Ok(Box::new(SecurityChoiceV33Success {
                        security_type: *security_type,
                    }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }

        #[diplomat::attr(auto, getter = "failure")]
        pub fn get_failure(&'a self) -> Result<Box<SecurityChoiceV33Failure<'a>>, Box<IronVncError>> {
            match &self.0 {
                ironvnc::rfc6143_pdu::handshake::SecurityChoiceV33::Failure { reason } => {
                    Ok(Box::new(SecurityChoiceV33Failure { reason: reason.clone() }))
                }
                _ => Err(IronVncErrorKind::IncorrectEnumType.into()),
            }
        }
    }

    pub enum SecurityChoiceV33Enum {
        Success,
        Failure,
    }

    #[diplomat::opaque]
    pub struct SecurityChoiceV33Success {
        pub security_type: ironvnc::core::SecurityType,
    }

    #[diplomat::opaque]
    pub struct SecurityChoiceV33Failure<'a> {
        pub reason: ironvnc::core::VncStr<'a>,
    }
}

use alloc::boxed::Box;
use core::any::Any;
use core::fmt::Debug;

use ironvnc_core::{Secret, SecurityType};

use crate::Sequence;
use crate::server_init_decoder::ServerInitDecoder;

pub const AES128_KEY_LEN: usize = 128 / 8;

pub trait TransportUpgradeTypeContext: Any {}

pub trait TransportUpgrade: Send + Sync + Debug {
    fn security_type(&self) -> SecurityType;

    fn context(&self) -> Option<Box<dyn TransportUpgradeTypeContext>> {
        None
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub enum AuthenticatedData {
    ArdSessionKey(Secret<[u8; AES128_KEY_LEN]>),
}

pub trait SecurityHandshake<T>: Sequence + core::fmt::Debug {
    fn security_type(&self) -> T;

    fn transport_upgrade_type(&mut self) -> Option<Box<dyn TransportUpgrade>> {
        None
    }

    fn mark_transport_as_upgraded(&mut self) {}

    fn authenticated_data(&self) -> Option<AuthenticatedData> {
        None
    }

    fn server_init_decoder(&self) -> Box<dyn ServerInitDecoder>;
}

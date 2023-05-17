mod none;

use alloc::vec::Vec;

pub use none::NoneEncryptor;

use crate::Error;

pub trait Encryptor {
    fn encrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error>;
}

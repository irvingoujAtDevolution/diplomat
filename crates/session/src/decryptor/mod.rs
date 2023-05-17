mod none;

use alloc::vec::Vec;

pub use none::NoneDecryptor;

use crate::Error;

pub trait Decryptor {
    fn decrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error>;
}

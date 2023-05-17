use alloc::vec::Vec;

use super::Encryptor;
use crate::Error;

#[derive(Debug, Default, Clone)]
pub struct NoneEncryptor;

impl Encryptor for NoneEncryptor {
    fn encrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(payload.as_ref().into())
    }
}

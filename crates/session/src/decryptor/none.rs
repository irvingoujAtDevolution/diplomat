use alloc::vec::Vec;

use super::Decryptor;
use crate::Error;

#[derive(Debug, Clone, Default)]
pub struct NoneDecryptor;

impl Decryptor for NoneDecryptor {
    fn decrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, Error> {
        Ok(payload.as_ref().into())
    }
}

use core::convert::Infallible;

use rand_core::{TryCryptoRng, TryRng};

#[derive(Debug, Default, Clone)]
pub struct DummyRand;

impl TryRng for DummyRand {
    type Error = Infallible;

    fn try_next_u32(&mut self) -> Result<u32, Self::Error> {
        Ok(0)
    }

    fn try_next_u64(&mut self) -> Result<u64, Self::Error> {
        Ok(0)
    }

    fn try_fill_bytes(&mut self, dst: &mut [u8]) -> Result<(), Self::Error> {
        dst.fill(0);
        Ok(())
    }
}

impl TryCryptoRng for DummyRand {}

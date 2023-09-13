use ironvnc_session::rand::VncRand;
use rand_core::{CryptoRng, OsRng, RngCore};

#[derive(Default)]
pub struct OsRand {
    rand: OsRng,
}

impl RngCore for OsRand {
    fn next_u32(&mut self) -> u32 {
        self.rand.next_u32()
    }

    fn next_u64(&mut self) -> u64 {
        self.rand.next_u64()
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        self.rand.fill_bytes(dest)
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        self.rand.try_fill_bytes(dest)
    }
}

impl CryptoRng for OsRand {}

impl VncRand for OsRand {
    fn boxed_clone(&self) -> Box<dyn VncRand> {
        Box::<OsRand>::default()
    }
}

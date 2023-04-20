use ironvnc_session::rand::{RandError, RngCore, VncRand};

#[derive(Debug, Default, Clone)]
pub struct DummyRand;

impl RngCore for DummyRand {
    fn next_u32(&mut self) -> u32 {
        0
    }

    fn next_u64(&mut self) -> u64 {
        0
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        dest.fill(0)
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), RandError> {
        dest.fill(0);

        Ok(())
    }
}

impl VncRand for DummyRand {
    fn boxed_clone(&self) -> Box<dyn VncRand> {
        Box::<DummyRand>::default()
    }
}

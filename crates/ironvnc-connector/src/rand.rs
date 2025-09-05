use ironvnc_core::WriteCursor;
use rand_core::CryptoRng;

// Convenience trait: `CryptoRng + Send + Sync`
pub trait VncRand: CryptoRng + Send + Sync {
    fn write_random_bytes(&mut self, length: usize, dst: &mut WriteCursor<'_>);
}

impl<T: CryptoRng + Send + Sync> VncRand for T {
    fn write_random_bytes(&mut self, length: usize, dst: &mut WriteCursor<'_>) {
        self.fill_bytes(&mut dst.remaining_mut()[0..length]);
        dst.advance(length);
    }
}

use ironvnc_core::WriteCursor;
use rand_core::CryptoRngCore;

// Convenience trait: `CryptoRngCore + Send + Sync`
pub trait VncRand: CryptoRngCore + Send + Sync {}

impl<T: CryptoRngCore + Send + Sync> VncRand for T {}

pub fn write_random_bytes<R: CryptoRngCore + ?Sized>(length: usize, rand: &mut R, dst: &mut WriteCursor<'_>) {
    rand.fill_bytes(&mut dst.remaining_mut()[0..length]);
    dst.advance(length);
}

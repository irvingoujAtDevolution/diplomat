use alloc::boxed::Box;

pub use ::rand_core::{CryptoRng, Error as RandError, RngCore};
use ironvnc_pdu::cursor::WriteCursor;

/// This trait is uses to pass the seeded random number generator
///
/// Some security types use random values to generate a nonce, private keys, and other similar stuff.
/// IronVNC protocol can be used in `no_std` and `wasm` environments. So it is unable to seed
/// the random number generator by itself securely.
pub trait VncRand: RngCore + CryptoRng + Send + Sync {
    fn boxed_clone(&self) -> Box<dyn VncRand>;
}

pub fn write_random_bytes(length: usize, rand: &mut dyn VncRand, dst: &mut WriteCursor<'_>) {
    rand.fill_bytes(&mut dst.remaining_mut()[0..length]);
    dst.advance(length);
}

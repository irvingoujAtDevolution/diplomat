use rand_core::CryptoRng;

use crate::WriteCursor;

/// Convenience trait combining [`CryptoRng`] with `Send + Sync`.
///
/// This trait is automatically implemented for any type that satisfies
/// `CryptoRng + Send + Sync`, providing a helper method for writing
/// cryptographically secure random bytes directly into a [`WriteCursor`].
pub trait VncRand: CryptoRng + Send + Sync {
    /// Fills `dst` with `length` cryptographically secure random bytes and advances the cursor.
    ///
    /// # Parameters
    ///
    /// * `length` – Number of random bytes to generate.
    /// * `dst` – The [`WriteCursor`] to write the random bytes into.
    ///
    /// # Panics
    ///
    /// Panics if the remaining capacity of `dst` is less than `length`.
    fn write_random_bytes(&mut self, length: usize, dst: &mut WriteCursor<'_>);
}

impl<T: CryptoRng + Send + Sync> VncRand for T {
    fn write_random_bytes(&mut self, length: usize, dst: &mut WriteCursor<'_>) {
        self.fill_bytes(&mut dst.remaining_mut()[0..length]);
        dst.advance(length);
    }
}

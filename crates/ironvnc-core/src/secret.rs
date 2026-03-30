use core::{fmt, mem};

use zeroize::{Zeroize, ZeroizeOnDrop};

/// Struct that securely holds a value of any type `T` by overriding [`Debug`](fmt::Debug) and [`Display`](fmt::Display) traits to not print the underlying value.
/// This way a secret can't be leaked accidentally by being logged.
///
/// # Note:
/// `T` must implement [`Zeroize`] as well.
#[derive(Eq, PartialEq, Default, Clone)]
#[cfg_attr(feature = "arbitrary", derive(arbitrary::Arbitrary))]
pub struct Secret<T: Zeroize>(T);

impl<T: Zeroize> Secret<T> {
    /// Creates a new [`Secret`] instance with the provided `inner` value.
    pub fn new(inner: T) -> Self {
        Self(inner)
    }

    /// Maps inner value of type `T` to any type `V` that implements [`From<T>`].
    pub fn map<V>(mut self) -> Secret<V>
    where
        V: Zeroize + From<T>,
        T: Default,
    {
        let inner = mem::take(&mut self.0);
        Secret::new(V::from(inner))
    }
}

impl<T> Zeroize for Secret<T>
where
    T: Zeroize,
{
    /// Zeros object from memory.
    fn zeroize(&mut self) {
        self.0.zeroize()
    }
}

impl<T: Zeroize> fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Secret")?;

        Ok(())
    }
}

impl<T: Zeroize> fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "(secret)")?;

        Ok(())
    }
}

impl<T: Zeroize> AsRef<T> for Secret<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

impl<T: Zeroize> AsMut<T> for Secret<T> {
    fn as_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: Zeroize> From<T> for Secret<T> {
    fn from(inner: T) -> Self {
        Self(inner)
    }
}

impl<T: Zeroize> ZeroizeOnDrop for Secret<T> {}

impl<T: Zeroize> Drop for Secret<T> {
    fn drop(&mut self) {
        self.0.zeroize()
    }
}

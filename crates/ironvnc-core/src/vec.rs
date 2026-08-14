use alloc::borrow::Cow;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::fmt;
use core::ops::{Deref, DerefMut};

/// VNC byte slice
#[derive(Clone, PartialEq, Eq)]
pub struct VncSlice<'a>(Cow<'a, [u8]>);

/// Owned version of a VncBytesSlice
pub type VncVec = VncSlice<'static>;

impl VncVec {
    /// Creates a new instance from a static byte array.
    pub const fn from_static(bytes: &'static [u8]) -> Self {
        Self(Cow::Borrowed(bytes))
    }

    /// Creates a new instance from a byte vector.
    pub const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(Cow::Owned(bytes))
    }
}

impl Default for VncVec {
    fn default() -> Self {
        Self(Cow::Owned(Vec::new()))
    }
}

impl<'a> VncSlice<'a> {
    /// Creates a new instance from a byte array.
    pub fn from_slice(bytes: &'a [u8]) -> Self {
        Self(Cow::Borrowed(bytes))
    }

    /// Consumes the `Self` and returns the inner data.
    pub fn into_inner(self) -> Cow<'a, [u8]> {
        self.0
    }

    /// Consumes the `Self` and returns the inner data as a [`VncVec`].
    pub fn into_owned(self) -> VncVec {
        VncSlice(Cow::Owned(self.0.into_owned()))
    }
}

impl VncSlice<'_> {
    /// Returns the underlying bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Consumes the `Self` and returns the inner data as a byte vector.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0.into_owned()
    }
}

impl<'a> From<&'a [u8]> for VncSlice<'a> {
    fn from(value: &'a [u8]) -> Self {
        Self::from_slice(value)
    }
}

impl From<Vec<u8>> for VncVec {
    fn from(value: Vec<u8>) -> Self {
        Self::from_bytes(value)
    }
}

impl Deref for VncSlice<'_> {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl DerefMut for VncSlice<'_> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [u8] {
        self.0.to_mut()
    }
}

impl AsRef<[u8]> for VncSlice<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Borrow<[u8]> for VncSlice<'_> {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl fmt::Debug for VncSlice<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VncByteSlice(")?;
        write!(f, "0x")?;
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02X}"))?;
        write!(f, ")")
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VncSlice<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let bytes = <&[u8]>::arbitrary(u)?;
        Ok(Self::from(bytes))
    }
}

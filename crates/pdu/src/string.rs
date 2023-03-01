use alloc::string::String;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::fmt;
use core::ops::Deref;

use bstr::{BStr, ByteSlice as _};
use bytes::Bytes;

/// Use this when handling VNC byte strings
///
/// The encoding used for strings in the protocol has historically often been
/// unspecified, or has changed between versions of the protocol. As a result,
/// there are a lot of implementations which use different, incompatible encodings.
/// Commonly those encodings have been ISO 8859-1 (also known as Latin-1) or
/// Windows code pages.
///
/// It is strongly recommended that new implementations use the UTF-8 encoding for
/// these strings. This allows full unicode support, yet retains good compatibility
/// with older RFB implementations.
///
/// New protocol additions that do not have a legacy problem should mandate the
/// UTF-8 encoding to provide full character support and to avoid any issues with
/// ambiguity.
///
/// All clients and servers should be prepared to receive invalid UTF-8 sequences
/// at all times. These can occur as a result of historical ambiguity or because of
/// bugs. Neither case should result in lost protocol synchronization.
///
/// Handling an invalid UTF-8 sequence is largely dependent on the role that string
/// plays. Modifying the string should only be done when the string is only used in
/// the user interface. It should be obvious in that case that the string has been
/// modified, e.g. by appending a notice to the string.
///
/// [Source](https://github.com/rfbproto/rfbproto/blob/master/rfbproto.rst#6string-encodings)
#[derive(Clone, PartialEq, Eq)]
pub struct VncString(Bytes);

impl VncString {
    pub const fn from_static(bytes: &'static [u8]) -> Self {
        Self(Bytes::from_static(bytes))
    }

    pub fn into_inner(self) -> Bytes {
        self.0
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }

    /// Returns a `BStr` wrapper on this string.
    ///
    /// The `bstr` crate enables us to handle arbitrary bytes that we expect to be mostly UTF-8.
    pub fn as_bstr(&self) -> &BStr {
        self.0.as_bstr()
    }
}

impl From<&[u8]> for VncString {
    fn from(value: &[u8]) -> Self {
        Self(Bytes::copy_from_slice(value))
    }
}

impl From<&str> for VncString {
    fn from(value: &str) -> Self {
        Self::from(value.as_bytes())
    }
}

impl From<Vec<u8>> for VncString {
    fn from(value: Vec<u8>) -> Self {
        Self(Bytes::from(value))
    }
}

impl From<String> for VncString {
    fn from(value: String) -> Self {
        Self::from(value.into_bytes())
    }
}

impl From<Bytes> for VncString {
    fn from(value: Bytes) -> Self {
        Self(value)
    }
}

impl From<VncString> for Bytes {
    fn from(value: VncString) -> Self {
        value.0
    }
}

impl Deref for VncString {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<[u8]> for VncString {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Borrow<[u8]> for VncString {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl fmt::Debug for VncString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("VncString").field(&self.as_bstr()).finish()
    }
}

impl fmt::Display for VncString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_bstr().fmt(f)
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VncString {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let bytes = <Vec<u8>>::arbitrary(u)?;
        Ok(Self::from(bytes))
    }
}

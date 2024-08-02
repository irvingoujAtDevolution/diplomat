use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;
use core::borrow::Borrow;
use core::fmt;
use core::ops::Deref;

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
pub struct VncStr<'a>(Cow<'a, [u8]>);

/// Owned version of `VncStr`.
pub type VncString = VncStr<'static>;

impl VncString {
    /// Creates a new instance from a static byte slice.
    pub const fn from_static(bytes: &'static [u8]) -> Self {
        Self(Cow::Borrowed(bytes))
    }

    /// Creates a new VncString instance from a vector of bytes.
    pub const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(Cow::Owned(bytes))
    }
}

impl<'a> VncStr<'a> {
    /// Creates a new empty instance.
    pub const fn new() -> Self {
        VncStr::from_static(&[])
    }

    /// Creates a new instance from a byte slice.
    pub fn from_slice(bytes: &'a [u8]) -> Self {
        Self(Cow::Borrowed(bytes))
    }

    /// Consumes the `Self` and returns the inner data.
    pub fn into_inner(self) -> Cow<'a, [u8]> {
        self.0
    }

    /// Consumes the `Self` and returns the inner data as a [`VncString`].
    pub fn into_owned(self) -> VncString {
        VncStr(Cow::Owned(self.0.into_owned()))
    }
}

impl VncStr<'_> {
    /// Gives an access to the inner data as a slice of bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Consumes the `Self` and returns the inner data as a vector of bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0.into_owned()
    }

    /// Returns a `BStr` wrapper on this string.
    ///
    /// The `bstr` crate enables us to handle arbitrary bytes that we expect to be mostly UTF-8.
    #[cfg(feature = "bstr")]
    pub fn as_bstr(&self) -> &bstr::BStr {
        use bstr::ByteSlice as _;
        self.0.as_bstr()
    }
}

impl<'a> From<&'a [u8]> for VncStr<'a> {
    fn from(value: &'a [u8]) -> Self {
        Self::from_slice(value)
    }
}

impl<'a> From<&'a str> for VncStr<'a> {
    fn from(value: &'a str) -> Self {
        Self::from(value.as_bytes())
    }
}

impl From<Vec<u8>> for VncString {
    fn from(value: Vec<u8>) -> Self {
        Self::from_bytes(value)
    }
}

impl From<String> for VncString {
    fn from(value: String) -> Self {
        Self::from(value.into_bytes())
    }
}

impl Deref for VncStr<'_> {
    type Target = [u8];

    #[inline]
    fn deref(&self) -> &[u8] {
        &self.0
    }
}

impl AsRef<[u8]> for VncStr<'_> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Borrow<[u8]> for VncStr<'_> {
    fn borrow(&self) -> &[u8] {
        self
    }
}

impl fmt::Debug for VncStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VncStr(")?;
        if let Ok(utf8) = core::str::from_utf8(&self.0) {
            fmt::Debug::fmt(utf8, f)?;
        } else {
            write!(f, "0x")?;
            self.0.iter().try_for_each(|byte| write!(f, "{byte:02X}"))?;
        }
        write!(f, ")")
    }
}

impl fmt::Display for VncStr<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&String::from_utf8_lossy(&self.0), f)
    }
}

#[cfg(feature = "arbitrary")]
impl<'a> arbitrary::Arbitrary<'a> for VncStr<'a> {
    fn arbitrary(u: &mut arbitrary::Unstructured<'a>) -> arbitrary::Result<Self> {
        let bytes = <&[u8]>::arbitrary(u)?;
        Ok(Self::from(bytes))
    }
}

impl<'a> Default for VncStr<'a> {
    fn default() -> Self {
        Self::new()
    }
}

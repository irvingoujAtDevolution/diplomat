use core::borrow::Borrow;

use crate::WinPath;

///  An owned, mutable Windows path (akin to [`String`]).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct WinPathBuf {
    inner: String,
}

impl WinPathBuf {
    /// Windows style slash.
    const SLASH: &'static str = "\\";

    /// Creates a new `WinPathBuf`.
    pub fn new() -> Self {
        Self { inner: String::new() }
    }

    /// Extends `self` with `path`.
    pub fn push(&mut self, path: impl AsRef<WinPath>) {
        if !self.inner.ends_with(Self::SLASH) && !self.inner.is_empty() {
            self.inner.push_str(Self::SLASH)
        }

        self.inner.push_str(path.as_ref().as_str())
    }

    /// Truncates `self` to [`self.parent`](WinPath::parent).
    pub fn pop(&mut self) -> bool {
        match self.parent() {
            Some(parent) => {
                self.inner = parent.as_str().to_owned();

                true
            }
            None => false,
        }
    }
}

impl core::fmt::Display for WinPathBuf {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.inner)
    }
}

impl<T: ?Sized + AsRef<str>> From<&T> for WinPathBuf {
    #[inline]
    fn from(s: &T) -> WinPathBuf {
        WinPathBuf {
            inner: s.as_ref().to_owned(),
        }
    }
}

impl From<String> for WinPathBuf {
    fn from(string: String) -> Self {
        WinPathBuf { inner: string }
    }
}

impl core::ops::Deref for WinPathBuf {
    type Target = WinPath;

    fn deref(&self) -> &WinPath {
        self.as_ref()
    }
}

impl AsRef<WinPath> for WinPathBuf {
    fn as_ref(&self) -> &WinPath {
        WinPath::new(self.inner.as_str())
    }
}

impl Borrow<WinPath> for WinPathBuf {
    fn borrow(&self) -> &WinPath {
        WinPath::new(self.inner.as_str())
    }
}

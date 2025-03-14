use crate::WinPathBuf;

/// A slice of a Windows path (akin to [`str`]).
#[derive(Debug, PartialEq)]
#[repr(transparent)]
pub struct WinPath {
    inner: str,
}

impl WinPath {
    /// Windows style slash.
    const SLASH: &'static str = "\\";

    /// Directly wraps a string slice as a `WinPath` slice.
    ///
    /// This is a zero cost conversion.
    pub fn new(s: &str) -> &Self {
        // SAFETY: `WinPath` is a transparent newtype over `str`, meaning their memory layouts
        // and alignments are identical. Moreover, `WinPath` does not introduce any additional invariants
        // that `str` doesn't already satisfy. Therefore, transmuting a `&str` to a `&WinPath` is safe.
        unsafe { core::mem::transmute::<&str, &WinPath>(s) }
    }

    /// Yields the underlying [`str`] slice.
    pub fn as_str(&self) -> &str {
        &self.inner
    }

    /// Returns the `WinPath` without its final component, if there is one.
    ///
    /// Returns [`None`] if the path terminates in a root or prefix, or if it’s the empty string.
    pub fn parent(&self) -> Option<&WinPath> {
        let mut path_parts = if self.inner.ends_with(Self::SLASH) {
            // If path ends with a slash, the first value from iterator will be an empty string.
            let mut path_parts = self.inner.rsplitn(3, Self::SLASH);
            let _ = path_parts.next();
            path_parts
        } else {
            self.inner.rsplitn(2, Self::SLASH)
        };

        let _ = path_parts.next();
        path_parts.next().map(WinPath::new)
    }

    /// Returns the final component of the `WinPath`, if there is one.
    pub fn file_name(&self) -> Option<&str> {
        let mut path_parts = if self.inner.ends_with(Self::SLASH) {
            // If path ends with a slash, the first value from iterator will be an empty string.
            let mut path_parts = self.inner.rsplitn(3, Self::SLASH);
            let _ = path_parts.next();
            path_parts
        } else {
            self.inner.rsplitn(2, Self::SLASH)
        };

        let file_name = path_parts.next();

        if file_name.is_some_and(|file_name| !file_name.is_empty()) {
            file_name
        } else {
            None
        }
    }

    /// Simplified version of a [`canonicalize`](https://doc.rust-lang.org/std/path/struct.PathBuf.html#method.canonicalize) method.
    ///
    /// Removes `..` and trailing or duplicating slashes from the path.
    pub fn normalize(&self) -> WinPathBuf {
        let components = self.as_str().split(Self::SLASH);

        let mut ret = WinPathBuf::new();

        for component in components {
            match component {
                ".." => {
                    ret.pop();
                }
                "" => (),
                component => ret.push(component),
            }
        }

        ret
    }
}

impl AsRef<WinPath> for &str {
    fn as_ref(&self) -> &WinPath {
        WinPath::new(self)
    }
}

impl AsRef<WinPath> for String {
    fn as_ref(&self) -> &WinPath {
        WinPath::new(self.as_str())
    }
}

impl<'a> From<&'a str> for &'a WinPath {
    fn from(value: &'a str) -> Self {
        WinPath::new(value)
    }
}

impl ToOwned for WinPath {
    type Owned = WinPathBuf;

    fn to_owned(&self) -> Self::Owned {
        WinPathBuf::from(&self.inner)
    }
}

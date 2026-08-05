#[diplomat::bridge]
pub mod ffi {
    use crate::error::ffi::{IronVncError, IronVncErrorKind};

    #[diplomat::opaque]
    pub struct SliceU8<'a>(pub &'a [u8]);

    // diplomat-tool's HIR lowering can't resolve an elided `'_` in the impl target here.
    #[expect(single_use_lifetimes)]
    impl<'a> SliceU8<'a> {
        pub fn len(&self) -> usize {
            self.0.len()
        }

        pub fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        pub fn fill(&self, to_fill: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if to_fill.len() < self.0.len() {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }

            to_fill.copy_from_slice(self.0);
            Ok(())
        }
    }

    #[diplomat::opaque]
    pub struct VecU8(pub Vec<u8>);

    impl VecU8 {
        pub fn len(&self) -> usize {
            self.0.len()
        }

        pub fn is_empty(&self) -> bool {
            self.0.is_empty()
        }

        pub fn fill(&self, to_fill: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if to_fill.len() < self.0.len() {
                return Err(IronVncErrorKind::BufferTooSmall.into());
            }

            to_fill.copy_from_slice(self.0.as_ref());
            Ok(())
        }
    }

    #[diplomat::opaque]
    pub struct Bytes(pub bytes::Bytes);

    #[diplomat::opaque]
    pub struct OptionalUsize(pub Option<usize>);

    impl OptionalUsize {
        pub fn is_some(&self) -> bool {
            self.0.is_some()
        }

        /// # Panics
        ///
        /// Panics if [`OptionalUsize`] contains the `None` variant.
        /// Make sure to handle that via calling [`OptionalUsize::is_some()`] beforehand.
        // FIXME: FFI should be panic free.
        pub fn unwrap(&self) -> usize {
            self.0.expect("`OptionalUsize` contains `None`")
        }
    }
}

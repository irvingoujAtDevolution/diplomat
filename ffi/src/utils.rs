#[diplomat::bridge]
pub mod ffi {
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

#[diplomat::bridge]
pub mod ffi {
    use crate::error::ffi::IronVncError;

    // Owned byte bag (media packets, RTCP, etc.) — can be large.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
    pub struct VecU8(pub Vec<u8>);

    impl VecU8 {
        pub fn from_bytes(bytes: &[u8]) -> Box<VecU8> {
            Box::new(VecU8(bytes.to_vec()))
        }

        pub fn get_size(&self) -> usize {
            self.0.len()
        }

        pub fn fill(&self, buffer: &mut [u8]) -> Result<(), Box<IronVncError>> {
            if buffer.len() < self.0.len() {
                return Err(ironvnc::core::Error::FieldTooBig {
                    name: "VecU8",
                    field: "self.0.len()",
                }
                .into());
            }
            buffer.copy_from_slice(&self.0);
            Ok(())
        }

        pub fn new_empty() -> Box<VecU8> {
            Box::new(VecU8(Vec::new()))
        }
    }

    // Shared-buffer owned bytes from the wire/decode path.
    #[diplomat::opaque]
    #[diplomat::attr(dotnet, manually_disposable)]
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

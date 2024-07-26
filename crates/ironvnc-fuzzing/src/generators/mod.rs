//! Test case generators.
//!
//! Test case generators take raw, unstructured input from a fuzzer
//! (e.g. libFuzzer) and translate that into a structured test case (e.g. a
//! valid PDU).
//!
//! These are generally implementations of the `Arbitrary` trait, or some
//! wrapper over an external tool, such that the wrapper implements the
//! `Arbitrary` trait for the wrapped external tool.

pub mod client_connector;

mod any_message;
pub use self::any_message::*;

mod encoding_context;
pub use self::encoding_context::*;

pub mod framebuffer_context;
pub use self::framebuffer_context::*;

pub mod framebuffer_update;
pub use self::framebuffer_update::*;

pub fn from_data<'a, T: arbitrary::Arbitrary<'a>>(data: &'a [u8]) -> arbitrary::Result<T> {
    let mut unstructured = arbitrary::unstructured::Unstructured::new(data);
    T::arbitrary(&mut unstructured)
}

#![expect(clippy::unwrap_used, reason = "unwrap is fine in tests")]
#![allow(
    clippy::arithmetic_side_effects,
    reason = "it's not necessary since tests run in debug anyway which enforce panic on integer overflow"
)]
#![allow(clippy::panic, reason = "panics are fine in tests")]

//! Extra Tier Test Suite
//!
//! Tests for the extra tier are all contained in this single crate, and organized in modules.
//! This is to prevent `rustc` to re-link the library crates with each of the integration
//! tests (one for each *.rs file / test crate under the `tests/` folder).
//! Performance implication: https://github.com/rust-lang/cargo/pull/5022#issuecomment-364691154
//!
//! This is also good for execution performance.
//! Cargo will run all tests from a single binary in parallel, but
//! binaries themselves are run sequentially.

use ironvnc_core::WriteBuf;
use ironvnc_session::{Extension, Session, SessionCallback, SessionResult};

mod ard;
mod common;
mod connection_sequence;
mod corre;
mod filtered_stream;
mod fuzz_regression;
mod idrac_messages;
mod pixel_format;
mod qemu_session;
mod rfbext_clipboard;
mod rfbext_session;
mod rre;
mod session;
mod tight_file_transfer;
mod ultra_file_transfer;
mod vencrypt;
mod vmware_session;
mod zrle;

#[test]
#[should_panic]
fn assert_extension_is_not_comparable() {
    struct A;
    let _ = Extension::new(A).eq(&Extension::new(A));
}

#[test]
#[should_panic]
fn assert_session_callback_is_not_comparable() {
    let func = |_: &mut Session, _: &mut WriteBuf| -> SessionResult<()> { Ok(()) };
    let _ = SessionCallback::new(func).eq(&SessionCallback::new(func));
}

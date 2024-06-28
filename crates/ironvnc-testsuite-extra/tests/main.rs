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

mod ard_scale_factor;
mod connection_sequence;
mod fuzz_regression;
mod ultra_file_transfer;

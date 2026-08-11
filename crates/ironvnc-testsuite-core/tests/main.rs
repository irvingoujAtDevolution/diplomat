//! Core Tier Test Suite
//!
//! Tests for the core tier are all contained in this single crate, and organized in modules.
//! This is to prevent `rustc` to re-link the library crates with each of the integration
//! tests (one for each *.rs file / test crate under the `tests/` folder).
//! Performance implication: https://github.com/rust-lang/cargo/pull/5022#issuecomment-364691154
//!
//! This is also good for execution performance.
//! Cargo will run all tests from a single binary in parallel, but
//! binaries themselves are run sequentially.

#![allow(
    unused_crate_dependencies,
    reason = "false positives because there is both a library and a binary"
)]
#![allow(
    clippy::arithmetic_side_effects,
    reason = "it's not necessary since tests run in debug anyway which enforce panic on integer overflow"
)]

mod ard;
mod connector;
mod core;
mod corre;
mod graphics;
mod hextile;
mod idrac;
mod mvs;
mod realvnc;
mod regression;
mod rfb;
mod rre;
mod session;
mod tight;
mod ultra;
mod vencrypt;
mod vmrc;
mod zrle;

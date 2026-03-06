// We pin the binaries to specific versions so we use the same artifact everywhere.
// Hash of this file is used in CI for caching.

use crate::bin_install::CargoPackage;

pub const DUVET: CargoPackage = CargoPackage::new("duvet", "0.4.1");
pub const CARGO_FUZZ: CargoPackage = CargoPackage::new("cargo-fuzz", "0.13.1");
pub const CARGO_LLVM_COV: CargoPackage = CargoPackage::new("cargo-llvm-cov", "0.6.18");
pub const TYPOS_CLI: CargoPackage = CargoPackage::new("typos-cli", "1.34.0").with_binary_name("typos");
pub const WASM_PACK: CargoPackage = CargoPackage::new("wasm-pack", "0.13.1");
pub const WABT_VERSION: &str = "1.0.37";
pub const NIGHTLY_TOOLCHAIN: &str = "nightly-2026-03-05";

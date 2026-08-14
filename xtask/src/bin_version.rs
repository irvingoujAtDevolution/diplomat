// We pin utility binaries to exact versions so every development environment uses the same artifact.
// Hash of this file is used in CI for caching.

use crate::bin_install::CargoPackage;

pub const DUVET: CargoPackage = CargoPackage::new("duvet", "0.4.2");
pub const CARGO_FUZZ: CargoPackage = CargoPackage::new("cargo-fuzz", "0.13.2");
pub const CARGO_LLVM_COV: CargoPackage = CargoPackage::new("cargo-llvm-cov", "0.8.7");
// Devolutions fork tag until rust-diplomat/diplomat#1250 lands on crates.io.
// `version` is what `diplomat-tool --version` reports (workspace 0.16.0).
// 0.16.0-devo.3 = upstream #1251 (native borrow RC) + #1250 (Result/Option Box<[u8]>).
pub const DIPLOMAT_TOOL: CargoPackage = CargoPackage::new("diplomat-tool", "0.16.0")
    .with_git_tag("https://github.com/Devolutions/diplomat", "0.16.0-devo.3");
pub const TYPOS_CLI: CargoPackage = CargoPackage::new("typos-cli", "1.48.0").with_binary_name("typos");
pub const WASM_PACK: CargoPackage = CargoPackage::new("wasm-pack", "0.15.0");
pub const WABT_VERSION: &str = "1.0.41";
pub const NIGHTLY_TOOLCHAIN: &str = "nightly-2026-07-19";

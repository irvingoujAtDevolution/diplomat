#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![allow(
    unused_crate_dependencies,
    reason = "false positives because there is both a library and a binary"
)]
#![allow(clippy::missing_panics_doc)]
#![allow(
    clippy::arithmetic_side_effects,
    reason = "it's not necessary since tests run in debug anyway which enforce panic on integer overflow"
)]
#![allow(clippy::panic, reason = "panics are fine in tests")]

use rand::rngs::{ChaCha8Rng, SysRng};
use rand::{Rng as _, SeedableRng as _};

pub mod mock;

#[cfg(windows)]
pub const HOST_PATH: &str = r"D:\";

#[cfg(not(windows))]
pub const HOST_PATH: &str = "/home/user/";

pub fn random_data(size: usize) -> Vec<u8> {
    let mut rand = ChaCha8Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha8Rng");
    let mut buf = vec![0; size];

    rand.fill_bytes(&mut buf);

    buf
}

pub fn make_rand() -> Box<ChaCha8Rng> {
    let rand = ChaCha8Rng::try_from_rng(&mut SysRng).expect("failed to construct ChaCha8Rng");
    Box::new(rand)
}

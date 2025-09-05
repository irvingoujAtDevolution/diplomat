#![doc = include_str!("../README.md")]

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{RngCore, SeedableRng};

pub mod mock;

#[cfg(windows)]
pub const HOST_PATH: &str = r"D:\";

#[cfg(not(windows))]
pub const HOST_PATH: &str = "/home/user/";

pub fn random_data(size: usize) -> Vec<u8> {
    let mut rand = ChaCha8Rng::from_os_rng();
    let mut buf = vec![0; size];

    rand.fill_bytes(&mut buf);

    buf
}

pub fn make_rand() -> Box<ChaCha8Rng> {
    let rand = ChaCha8Rng::from_os_rng();
    Box::new(rand)
}

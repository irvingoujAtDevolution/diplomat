#![doc = include_str!("../README.md")]

pub mod mock;

#[cfg(windows)]
pub const HOST_PATH: &str = r"D:\";

#[cfg(not(windows))]
pub const HOST_PATH: &str = "/home/user/";

pub fn random_data(size: usize) -> Vec<u8> {
    use rand_core::{OsRng, RngCore};

    let mut buf = vec![0; size];

    OsRng.fill_bytes(&mut buf);

    buf
}

#![doc = include_str!("../README.md")]

pub mod mock;

#[cfg(windows)]
pub const HOST_PATH: &str = r"D:\";

#[cfg(not(windows))]
pub const HOST_PATH: &str = "/home/user/";

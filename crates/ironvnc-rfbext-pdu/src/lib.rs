#![doc = include_str!("../README.md")]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod continuous_updates;
pub mod encoding;
pub mod screen;

pub mod fence;

pub mod copy_rect;
pub mod desktop_name;

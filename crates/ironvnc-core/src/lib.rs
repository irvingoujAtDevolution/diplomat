#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]
#![warn(clippy::std_instead_of_alloc)]
#![warn(clippy::std_instead_of_core)]
#![cfg_attr(doc, warn(missing_docs))]

extern crate alloc;

#[cfg(not(feature = "std"))]
pub use alloc::collections::BTreeMap as Map;
#[cfg(feature = "std")]
pub use std::collections::HashMap as Map;

#[macro_use]
mod macros;

mod cursor;
pub use self::cursor::*;
mod decode;
pub use self::decode::*;
mod encode;
pub use self::encode::*;
mod encoding;
pub use self::encoding::*;
mod error;
pub use self::error::*;
mod find_length;
pub use self::find_length::*;
mod hint;
pub use self::hint::*;
mod into_owned;
pub use self::into_owned::*;
mod marker;
pub use self::marker::*;
mod named;
pub use self::named::*;
mod padding;
pub use self::padding::*;
mod pixel_format;
pub use self::pixel_format::*;
mod checked_pixel_format;
pub use self::checked_pixel_format::*;
mod security;
pub use self::security::*;
mod string;
pub use self::string::*;
mod vec;
pub use self::vec::*;
mod write_buf;
pub use self::write_buf::*;

#[cfg(feature = "arbitrary")]
mod arbitrary;
#[cfg(feature = "arbitrary")]
pub use self::arbitrary::*;

mod secret;
pub use self::secret::*;

mod rand;
pub use self::rand::*;

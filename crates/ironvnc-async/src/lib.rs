#![doc = include_str!("../README.md")]

#[macro_use]
extern crate tracing;

pub mod connector;
pub mod framed;

pub mod codec;

pub mod transport;

#[cfg(all(feature = "tokio", feature = "futures"))]
compile_error!("Only \"tokio\" or \"futures\" should be enabled at a time.");

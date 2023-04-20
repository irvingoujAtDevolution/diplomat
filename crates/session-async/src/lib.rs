#[macro_use]
extern crate tracing;

pub mod connector;
pub mod framed;
pub mod rand;

#[cfg(feature = "tokio")]
pub mod codec;

#[cfg(all(feature = "tokio", feature = "futures"))]
compile_error!("Only \"tokio\" or \"futures\" should be enabled at a time.");

#![doc = include_str!("../README.md")]

#[macro_use]
extern crate tracing;

mod idrac_filter;
pub use idrac_filter::IdracFilter;

#![doc = include_str!("../README.md")]

#[macro_use]
extern crate tracing;

mod session;
pub use session::{
    BootOperationAction, ChatActive, IDracData, IDracPreset, PowerOperationAction, UpdateStatisticsAction,
    VFlashBootAction,
};

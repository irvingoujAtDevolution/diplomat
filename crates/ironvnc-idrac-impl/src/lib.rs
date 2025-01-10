#![doc = include_str!("../README.md")]

#[macro_use]
extern crate tracing;
mod session;

pub use session::{
    transfer_session_state, BootOperationAction, ChatActive, IDracContext, IDracPreset, PowerOperationAction,
    UpdateStatisticsAction, VFlashBootAction,
};

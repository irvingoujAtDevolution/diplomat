#![doc = include_str!("../README.md")]

#[macro_use]
extern crate tracing;
mod session;

pub use session::{
    BootOperationAction, ChatActive, IDracContext, IDracPreset, PowerOperationAction, UpdateStatisticsAction,
    VFlashBootAction, transfer_session_state,
};

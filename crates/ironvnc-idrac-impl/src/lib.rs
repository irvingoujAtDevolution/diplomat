#![cfg_attr(doc, doc = include_str!("../README.md"))]

mod session;

pub use session::{
    BootOperationAction, ChatActive, IDracContext, IDracPreset, PowerOperationAction, UpdateStatisticsAction,
    VFlashBootAction, transfer_session_state,
};

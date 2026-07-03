#![cfg_attr(doc, doc = include_str!("../README.md"))]
#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;
extern crate core;

mod builder;
mod desktop_size;
mod event;
mod extensions;
mod handler;
mod session;

// FIXME(@CBenoit): using `anyhow` for experimenting around, but we should consider using another error type in the future.
pub use anyhow::Result as SessionResult;
pub use ironvnc_graphics::{Framebuffer, PixelLayout};

pub use self::builder::*;
pub use self::desktop_size::*;
pub use self::event::*;
pub use self::extensions::{Extension, Extensions};
pub use self::handler::*;
pub use self::session::*;

//! Freezes Wayland outputs: one layer-shell overlay per output showing a captured
//! `wl_buffer` as it is.

mod error;
mod freeze;
mod state;

pub use error::Error;
pub use freeze::{Freeze, freeze};

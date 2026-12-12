//! Freezes Wayland outputs: one layer-shell overlay per output showing a captured
//! `wl_buffer` as it is, or an image uploaded into shared memory.

mod error;
mod freeze;
mod state;

pub use error::Error;
pub use freeze::{Freeze, freeze, freeze_images};

//! waysip's design system: how the overlay looks, drawn on a CPU vector canvas from plain
//! values (waysip-core's style, sizes and positions). It knows nothing of Wayland or of the
//! selection's rules: the view model says what is where, this draws it.
//!
//! [`tokens`] are the look's measures, [`atoms`] draw one thing each (the backdrop, a box,
//! the selection's rectangle, a handle, text), [`molecules`] put them together (a frame of
//! the selection, the output panel), and [`Canvas`] holds one output's drawing state.

#![forbid(unsafe_code)]

pub mod atoms;
pub mod canvas;
pub mod molecules;
pub mod tokens;

use thiserror::Error;

/// Why drawing failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum DrawError {
    /// A surface size exceeds the renderer's pixel limit.
    #[error("size {width}x{height} exceeds renderer limits")]
    InvalidSize {
        /// Pixels across.
        width: i32,
        /// Pixels down.
        height: i32,
    },
}

pub use canvas::{Canvas, CanvasError};
pub use molecules::panel::Panel;
pub use molecules::selection::{Frame, Label, label_origin};
pub use molecules::sprite::Sprite;

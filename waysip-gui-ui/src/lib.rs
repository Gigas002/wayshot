//! waysip's design system: how the overlay looks, drawn on a cairo canvas from plain values
//! (waysip-core's style, sizes and positions). It knows nothing of Wayland or of the
//! selection's rules: the view model says what is where, this draws it.
//!
//! [`tokens`] are the look's measures, [`atoms`] draw one thing each (the backdrop, a box,
//! the selection's rectangle, a handle, text), [`molecules`] put them together (a frame of
//! the selection, the output panel), and [`Canvas`] holds one output's drawing state.

pub mod atoms;
pub mod canvas;
pub mod molecules;
pub mod tokens;

/// Why drawing failed: cairo's error, named here so callers needn't depend on cairo.
pub use cairo::Error as DrawError;
pub use canvas::{Canvas, CanvasError};
pub use molecules::panel::Panel;
pub use molecules::selection::{Frame, Label, label_origin};

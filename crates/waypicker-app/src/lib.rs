//! waypicker's use case: the color of the pixel at a point.
//!
//! [`pick`] runs against waypicker-core's [`PixelSource`] port, [`WaylandSource`] in
//! production and a fake in tests.

mod error;
mod pick;
mod wayland;

pub use error::Error;
pub use pick::pick;
pub use wayland::WaylandSource;
/// What the frontend needs of waypicker-core, so it depends on this crate only.
pub use waypicker_core::{
    Color, ColorOutput, Error as InputError, PixelSource, Position, parse_point,
};

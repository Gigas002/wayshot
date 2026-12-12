//! waypicker's use case: the color of the pixel at a point.
//!
//! [`pick`] runs against waypicker-core's [`PixelSource`] port, [`SystemSource`] in
//! production ([`WaylandSource`], or with `kwin` KWin's ScreenShot2 on KDE) and a fake in
//! tests.

mod error;
#[cfg(feature = "kwin")]
mod kwin;
mod pick;
mod system;
mod wayland;

pub use error::Error;
#[cfg(feature = "kwin")]
pub use kwin::KWinSource;
pub use pick::pick;
pub use system::SystemSource;
pub use wayland::WaylandSource;
/// What the frontend needs of waypicker-core, so it depends on this crate only.
pub use waypicker_core::{
    Color, ColorOutput, Error as InputError, PixelSource, Position, parse_point,
};

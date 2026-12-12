//! The port to the screen, implemented by `waypicker-app`'s Wayland source and by fakes in
//! tests.

use crate::{Color, Position};

/// Where pixels come from.
pub trait PixelSource {
    /// Why reading a pixel failed.
    type Error;

    /// The color of the pixel at `point`, in the layout's logical coordinates.
    fn pixel(&mut self, point: Position) -> Result<Color, Self::Error>;
}

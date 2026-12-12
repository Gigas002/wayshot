//! waypicker's domain: colors and their formats, the point to pick, and the port to the
//! screen, without IO.

pub mod color;
mod error;
pub mod point;
pub mod port;

pub use color::{Color, ColorOutput};
pub use error::Error;
pub use point::parse_point;
pub use port::PixelSource;
pub use waycapture_core::Position;

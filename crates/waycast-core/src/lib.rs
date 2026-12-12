//! waycast's domain: stream parameters, frame pacing, buffer layouts, format mapping and
//! the ports to a GPU backend and a frame sink, without IO.

#![forbid(unsafe_code)]

mod error;
pub mod format;
pub mod pacing;
pub mod stream;

pub use error::Error;
pub use pacing::{Pacer, RateLimit};
pub use stream::{StreamFormat, StreamParams};
pub use waycapture_core::{LogicalRegion, PixelFormat, Size};

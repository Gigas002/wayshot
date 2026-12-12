//! waycast's domain: stream parameters, frame pacing, buffer layouts, format mapping and
//! the ports to a GPU backend and a frame sink, without IO.

#![forbid(unsafe_code)]

pub mod format;

pub use waycapture_core::PixelFormat;

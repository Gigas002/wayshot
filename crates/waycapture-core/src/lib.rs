//! `waycapture-core`: pure domain types and algorithms for wayshot, without IO or Wayland.
//!
//! Covers outputs and captured frames as plain values, logical and embedded regions, slurp geometry parsing, output transforms and
//! scale math, SHM pixel conversion and stride-aware extraction/cropping, resize filter
//! selection, opaque alpha stripping, and pixel color formatting.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod color;
#[cfg(feature = "image")]
pub mod compose;
pub mod error;
pub mod frame;
pub mod output;
pub mod pixel;
pub mod region;
pub mod transform;

pub use color::{ColorOutput, format_pixel, rgb_to_hsl};
pub use error::CoreError;
pub use frame::{Frame, Pixels};
pub use output::OutputInfo;
pub use pixel::{
    ColorFormat, PixelFormat, ResizeFilter, convert_inplace, extract_frame_pixels, resize_plan,
    strip_opaque_alpha,
};
pub use region::{
    EmbeddedRegion, LogicalRegion, Position, Region, Size, SlurpParts, bounding_box,
    parse_slurp_geometry, physical_crop, split_slurp_geometry,
};
pub use transform::Transform;

/// The `image` crate (without codecs) [`compose`] makes images with.
#[cfg(feature = "image")]
pub use image;

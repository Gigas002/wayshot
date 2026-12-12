//! A captured frame as plain values: the compositor's pixels, how to read them and where
//! they go in the layout. Turning frames into an image is the `image` feature's.

use crate::error::CoreError;
use crate::pixel::{ColorFormat, PixelFormat, convert_inplace, extract_frame_pixels};
use crate::region::{LogicalRegion, Region, Size};
use crate::transform::Transform;

#[cfg(test)]
mod tests;

/// One captured buffer, in the compositor's format, over memory `D` (a mapping of the
/// shared memory the compositor wrote, or any bytes).
#[derive(Debug)]
pub struct Frame<D> {
    /// The compositor's pixel format.
    pub format: PixelFormat,
    /// The buffer's size, unrotated, in pixels.
    pub size: Size,
    /// Bytes per row.
    pub stride: usize,
    /// How the output is turned: the pixels are turned back when read.
    pub transform: Transform,
    /// The part of the layout the frame shows.
    pub logical_region: LogicalRegion,
    /// The part of the turned frame to keep, in pixels; the whole frame without one.
    pub crop: Option<Region>,
    /// The pixels.
    pub data: D,
}

/// A frame's pixels upright, cropped and tightly packed: RGB or RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// Three or four bytes a pixel.
    pub color: ColorFormat,
    /// The size in pixels.
    pub size: Size,
    /// The bytes.
    pub data: Vec<u8>,
}

impl<D: AsRef<[u8]> + AsMut<[u8]>> Frame<D> {
    /// The pixels upright and cropped, converted in place to RGB or RGBA first (the frame's
    /// memory is changed, so a frame is read once).
    ///
    /// # Errors
    ///
    /// [`CoreError::BufferTooSmall`] when the memory, the stride or the crop don't fit the
    /// size.
    pub fn into_pixels(mut self) -> Result<Pixels, CoreError> {
        let color = convert_inplace(self.format, self.data.as_mut());
        let (size, data) = extract_frame_pixels(
            self.data.as_ref(),
            self.size,
            self.stride,
            color,
            self.transform,
            self.crop,
        )?;
        Ok(Pixels { color, size, data })
    }
}

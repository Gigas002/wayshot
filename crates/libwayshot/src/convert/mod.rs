//! In-place conversion from Wayland `wl_shm::Format` buffers to `image::ColorType`,
//! delegating the pixel math to [`waycapture_core::pixel`].

use image::ColorType;
use waycapture_core::{ColorFormat, PixelFormat, convert_inplace};
use wayland_client::protocol::wl_shm;

#[cfg(test)]
mod tests;

/// Converts raw compositor pixel data in place into a supported [`ColorType`].
pub trait Convert {
    /// Convert raw image data into output type, returning the resulting [`ColorType`].
    fn convert_inplace(&self, data: &mut [u8]) -> ColorType;
}

struct CoreConverter(PixelFormat);

impl Convert for CoreConverter {
    fn convert_inplace(&self, data: &mut [u8]) -> ColorType {
        match convert_inplace(self.0, data) {
            ColorFormat::Rgb8 => ColorType::Rgb8,
            ColorFormat::Rgba8 => ColorType::Rgba8,
        }
    }
}

/// Maps a Wayland [`wl_shm::Format`] to a domain [`PixelFormat`], if supported.
pub(crate) fn shm_to_pixel_format(format: wl_shm::Format) -> Option<PixelFormat> {
    match format {
        wl_shm::Format::Xbgr8888 => Some(PixelFormat::Xbgr8888),
        wl_shm::Format::Abgr8888 => Some(PixelFormat::Abgr8888),
        wl_shm::Format::Xrgb8888 => Some(PixelFormat::Xrgb8888),
        wl_shm::Format::Argb8888 => Some(PixelFormat::Argb8888),
        wl_shm::Format::Xbgr2101010 => Some(PixelFormat::Xbgr2101010),
        wl_shm::Format::Abgr2101010 => Some(PixelFormat::Abgr2101010),
        wl_shm::Format::Bgr888 => Some(PixelFormat::Bgr888),
        _ => None,
    }
}

/// Creates a format converter for `format`, or returns `None` if unsupported.
pub fn create_converter(format: wl_shm::Format) -> Option<Box<dyn Convert>> {
    shm_to_pixel_format(format).map(|pf| Box::new(CoreConverter(pf)) as Box<dyn Convert>)
}

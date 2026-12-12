//! KWin's image formats (`QImage::Format`) as the frame formats they are.

use waycapture_core::PixelFormat;

use crate::Error;

#[cfg(test)]
mod tests;

/// The frame format of KWin's `QImage::Format` number `qimage`: the 32-bit formats, in
/// memory as the DRM formats of the same bytes. Premultiplied alpha is read as straight
/// (a screenshot is opaque).
///
/// # Errors
///
/// [`Error::Format`] for any other.
pub(crate) fn pixel_format(qimage: u32) -> Result<PixelFormat, Error> {
    Ok(match qimage {
        // RGB32 (0xffRRGGBB), ARGB32, ARGB32_Premultiplied: B, G, R, A in memory.
        4 => PixelFormat::Xrgb8888,
        5 | 6 => PixelFormat::Argb8888,
        // RGBX8888, RGBA8888, RGBA8888_Premultiplied: R, G, B, A in memory.
        16 => PixelFormat::Xbgr8888,
        17 | 18 => PixelFormat::Abgr8888,
        other => return Err(Error::Format(other)),
    })
}

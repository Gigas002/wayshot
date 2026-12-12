//! Pixel format conversion, stride-aware frame extraction and cropping, resize filter
//! selection, and opaque alpha stripping.

use crate::error::CoreError;
use crate::region::{Region, Size};
use crate::transform::Transform;

#[cfg(test)]
mod tests;

/// Supported Wayland shared-memory pixel formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PixelFormat {
    /// 32-bit `XBGR8888` (already RGBA byte order on little-endian).
    Xbgr8888,
    /// 32-bit `ABGR8888` (already RGBA byte order on little-endian).
    Abgr8888,
    /// 32-bit `XRGB8888` (BGRA byte order on little-endian; R and B swapped).
    Xrgb8888,
    /// 32-bit `ARGB8888` (BGRA byte order on little-endian; R and B swapped).
    Argb8888,
    /// 32-bit 10-bit-per-channel `XBGR2101010`.
    Xbgr2101010,
    /// 32-bit 10-bit-per-channel `ABGR2101010`.
    Abgr2101010,
    /// 24-bit `BGR888` (3 bytes per pixel).
    Bgr888,
}

/// Output channel layout produced after in-place format conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorFormat {
    /// 3 bytes per pixel (`RGB8`).
    Rgb8,
    /// 4 bytes per pixel (`RGBA8`).
    Rgba8,
}

impl ColorFormat {
    /// Bytes per pixel.
    pub fn bpp(self) -> usize {
        match self {
            Self::Rgb8 => 3,
            Self::Rgba8 => 4,
        }
    }
}

/// Resampling filter chosen when upscaling a lower-DPI output for compositing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResizeFilter {
    /// Bilinear filter for integer-DPI moderate upscaling.
    Triangle,
    /// Bicubic filter for fractional-DPI moderate upscaling.
    CatmullRom,
    /// High-quality Lanczos3 filter for large (>= 2×) upscaling factors.
    Lanczos3,
}

const SHIFT10BITS_1: u32 = 20;
const SHIFT10BITS_2: u32 = 10;
const SCALING_LEFT_THRESHOLD: f64 = 2.0;

fn convert10_to_8(color: u32) -> u8 {
    ((color >> 2) & 255) as u8
}

/// What `format`'s pixels become when converted: every format keeps its bytes per pixel,
/// so pixels can be cropped and turned before or after the conversion alike.
pub fn converted_color(format: PixelFormat) -> ColorFormat {
    match format {
        PixelFormat::Bgr888 => ColorFormat::Rgb8,
        _ => ColorFormat::Rgba8,
    }
}

/// Converts raw compositor pixel bytes in place into tightly laid-out RGB8 or RGBA8 pixels
/// (preserving row stride).
pub fn convert_inplace(format: PixelFormat, data: &mut [u8]) -> ColorFormat {
    match format {
        PixelFormat::Xbgr8888 | PixelFormat::Abgr8888 => ColorFormat::Rgba8,
        PixelFormat::Xrgb8888 | PixelFormat::Argb8888 => {
            for chunk in data.as_chunks_mut::<4>().0 {
                chunk.swap(0, 2);
            }
            ColorFormat::Rgba8
        }
        PixelFormat::Xbgr2101010 | PixelFormat::Abgr2101010 => {
            for chunk in data.as_chunks_mut::<4>().0 {
                let pixel = u32::from_le_bytes(*chunk);
                let r = convert10_to_8(pixel >> SHIFT10BITS_1);
                let g = convert10_to_8(pixel >> SHIFT10BITS_2);
                let b = convert10_to_8(pixel);
                chunk[0] = b;
                chunk[1] = g;
                chunk[2] = r;
                chunk[3] = 255;
            }
            ColorFormat::Rgba8
        }
        PixelFormat::Bgr888 => ColorFormat::Rgb8,
    }
}

/// Extracts packed pixels from a stride-padded frame buffer, applying `transform` and an
/// optional `crop` (expressed in rotated image coordinates).
///
/// For unrotated frames with a crop, only the cropped rectangle's rows are allocated and
/// copied.
///
/// # Errors
///
/// Returns [`CoreError::BufferTooSmall`] if `stride`, `data.len()`, or `crop` are out of
/// bounds for `size` and `color`.
pub fn extract_frame_pixels(
    data: &[u8],
    size: Size,
    stride: usize,
    color: ColorFormat,
    transform: Transform,
    crop: Option<Region>,
) -> Result<(Size, Vec<u8>), CoreError> {
    let bpp = color.bpp();
    let w = usize::try_from(size.width).map_err(|_| CoreError::BufferTooSmall)?;
    let h = usize::try_from(size.height).map_err(|_| CoreError::BufferTooSmall)?;
    let row = w.checked_mul(bpp).ok_or(CoreError::BufferTooSmall)?;
    if h > 0 {
        if stride < row {
            return Err(CoreError::BufferTooSmall);
        }
        let needed = stride
            .checked_mul(h - 1)
            .and_then(|v| v.checked_add(row))
            .ok_or(CoreError::BufferTooSmall)?;
        if data.len() < needed {
            return Err(CoreError::BufferTooSmall);
        }
    }

    if transform == Transform::Normal
        && let Some(crop) = crop
    {
        let x = usize::try_from(crop.position.x).map_err(|_| CoreError::BufferTooSmall)?;
        let y = usize::try_from(crop.position.y).map_err(|_| CoreError::BufferTooSmall)?;
        let cw = usize::try_from(crop.size.width).map_err(|_| CoreError::BufferTooSmall)?;
        let ch = usize::try_from(crop.size.height).map_err(|_| CoreError::BufferTooSmall)?;
        if x.checked_add(cw).is_none_or(|end| end > w)
            || y.checked_add(ch).is_none_or(|end| end > h)
        {
            return Err(CoreError::BufferTooSmall);
        }
        let crop_row = cw.checked_mul(bpp).ok_or(CoreError::BufferTooSmall)?;
        let total = crop_row.checked_mul(ch).ok_or(CoreError::BufferTooSmall)?;
        let mut pixels = vec![0u8; total];
        if crop_row > 0 {
            for (v, out) in pixels.chunks_exact_mut(crop_row).enumerate() {
                let start = (y + v) * stride + x * bpp;
                out.copy_from_slice(&data[start..start + crop_row]);
            }
        }
        return Ok((crop.size, pixels));
    }

    let rotated = transform.rotated_size(size);
    let out_w = usize::try_from(rotated.width).map_err(|_| CoreError::BufferTooSmall)?;
    let out_h = usize::try_from(rotated.height).map_err(|_| CoreError::BufferTooSmall)?;
    let full_len = out_w
        .checked_mul(out_h)
        .and_then(|v| v.checked_mul(bpp))
        .ok_or(CoreError::BufferTooSmall)?;
    let mut pixels = vec![0u8; full_len];

    if transform == Transform::Normal {
        if row > 0 {
            for (v, out) in pixels.chunks_exact_mut(row).enumerate() {
                out.copy_from_slice(&data[v * stride..v * stride + row]);
            }
        }
    } else {
        for v in 0..h {
            let source_row = &data[v * stride..v * stride + row];
            for (u, pixel) in source_row.chunks_exact(bpp).enumerate() {
                let (x, y) = transform.map_pixel(u as u32, v as u32, size);
                let at = (y as usize * out_w + x as usize) * bpp;
                pixels[at..at + bpp].copy_from_slice(pixel);
            }
        }
    }

    let Some(crop) = crop else {
        return Ok((rotated, pixels));
    };
    let x = usize::try_from(crop.position.x).map_err(|_| CoreError::BufferTooSmall)?;
    let y = usize::try_from(crop.position.y).map_err(|_| CoreError::BufferTooSmall)?;
    let cw = usize::try_from(crop.size.width).map_err(|_| CoreError::BufferTooSmall)?;
    let ch = usize::try_from(crop.size.height).map_err(|_| CoreError::BufferTooSmall)?;
    if x.checked_add(cw).is_none_or(|end| end > out_w)
        || y.checked_add(ch).is_none_or(|end| end > out_h)
    {
        return Err(CoreError::BufferTooSmall);
    }
    let crop_row = cw.checked_mul(bpp).ok_or(CoreError::BufferTooSmall)?;
    let total = crop_row.checked_mul(ch).ok_or(CoreError::BufferTooSmall)?;
    let mut cropped = vec![0u8; total];
    if crop_row > 0 {
        let out_stride = out_w * bpp;
        for (v, out) in cropped.chunks_exact_mut(crop_row).enumerate() {
            let start = (y + v) * out_stride + x * bpp;
            out.copy_from_slice(&pixels[start..start + crop_row]);
        }
    }
    Ok((crop.size, cropped))
}

/// Decides whether an output image of `image_size` (representing `logical_size`) needs
/// upscaling to match `max_scale`, returning the target dimensions and [`ResizeFilter`].
pub fn resize_plan(
    image_size: Size,
    logical_size: Size,
    max_scale: f64,
) -> Option<(Size, ResizeFilter)> {
    if image_size.width == 0 || logical_size.width == 0 {
        return None;
    }
    let scale = f64::from(image_size.width) / f64::from(logical_size.width);
    let scaling_left = max_scale / scale;
    if scaling_left <= 1.0 {
        return None;
    }
    let filter = if scaling_left >= SCALING_LEFT_THRESHOLD {
        ResizeFilter::Lanczos3
    } else if (max_scale - max_scale.round()).abs() < 1e-3 {
        ResizeFilter::Triangle
    } else {
        ResizeFilter::CatmullRom
    };
    let target = Size {
        width: (f64::from(image_size.width) * scaling_left).round() as u32,
        height: (f64::from(image_size.height) * scaling_left).round() as u32,
    };
    Some((target, filter))
}

/// If every pixel in an RGBA8 slice is opaque (`a == 255`), returns tightly packed RGB8
/// bytes; returns `None` if any pixel has transparency or the slice is not a multiple of 4.
pub fn strip_opaque_alpha(rgba: &[u8]) -> Option<Vec<u8>> {
    let (pixels, rest) = rgba.as_chunks::<4>();
    if !rest.is_empty() || !pixels.iter().all(|p| p[3] == 255) {
        return None;
    }
    let mut rgb = Vec::with_capacity(pixels.len() * 3);
    for &[r, g, b, _] in pixels {
        rgb.extend_from_slice(&[r, g, b]);
    }
    Some(rgb)
}

//! Frames into one image (the `image` feature): each frame read upright, scaled up to the
//! sharpest output's scale where outputs differ, and placed on a transparent canvas over
//! the captured region. `image` is used without codecs: encoding is the caller's.

use std::thread;

use image::{DynamicImage, RgbImage, RgbaImage, imageops::FilterType};

use crate::error::CoreError;
use crate::frame::{Frame, Pixels};
use crate::pixel::{ColorFormat, ResizeFilter, resize_plan};
use crate::region::{LogicalRegion, Size};

#[cfg(test)]
mod tests;

impl Pixels {
    /// The pixels as an image.
    ///
    /// # Errors
    ///
    /// [`CoreError::BufferTooSmall`] when the bytes don't fill the size.
    pub fn into_image(self) -> Result<DynamicImage, CoreError> {
        let Size { width, height } = self.size;
        match self.color {
            ColorFormat::Rgb8 => {
                RgbImage::from_raw(width, height, self.data).map(DynamicImage::from)
            }
            ColorFormat::Rgba8 => {
                RgbaImage::from_raw(width, height, self.data).map(DynamicImage::from)
            }
        }
        .ok_or(CoreError::BufferTooSmall)
    }
}

impl<D: AsRef<[u8]> + AsMut<[u8]>> Frame<D> {
    /// The frame as an image, upright and cropped, at its own resolution.
    ///
    /// # Errors
    ///
    /// As [`Frame::into_pixels`].
    pub fn into_image(self) -> Result<DynamicImage, CoreError> {
        self.into_pixels()?.into_image()
    }
}

fn to_filter(filter: ResizeFilter) -> FilterType {
    match filter {
        ResizeFilter::Triangle => FilterType::Triangle,
        ResizeFilter::CatmullRom => FilterType::CatmullRom,
        ResizeFilter::Lanczos3 => FilterType::Lanczos3,
    }
}

/// `image`, showing `logical_size` of the layout, scaled up to `max_scale` pixels per
/// logical pixel when it has fewer (an output of lower scale among sharper ones).
pub fn scale_up(image: DynamicImage, logical_size: Size, max_scale: f64) -> DynamicImage {
    let size = Size {
        width: image.width(),
        height: image.height(),
    };
    match resize_plan(size, logical_size, max_scale) {
        Some((target, filter)) => {
            image::imageops::resize(&image, target.width, target.height, to_filter(filter)).into()
        }
        None => image,
    }
}

/// `frames` as one image of `region` at `max_scale` pixels per logical pixel: each frame
/// read and scaled on its own thread, then placed where its logical region is. Parts no
/// frame covers stay transparent. A single frame exactly covering the region is returned
/// as it is.
///
/// # Errors
///
/// [`CoreError::NoOutputs`] without frames, and what reading a frame fails with.
///
/// # Panics
///
/// Re-raises a panic of a frame's thread (a bug, not an input).
pub fn compose<D>(
    frames: Vec<Frame<D>>,
    region: LogicalRegion,
    max_scale: f64,
) -> Result<DynamicImage, CoreError>
where
    D: AsRef<[u8]> + AsMut<[u8]> + Send,
{
    if frames.is_empty() {
        return Err(CoreError::NoOutputs);
    }
    let images = thread::scope(|scope| {
        let handles: Vec<_> = frames
            .into_iter()
            .map(|frame| {
                scope.spawn(move || {
                    let logical = frame.logical_region;
                    let image = frame.into_image()?;
                    Ok((scale_up(image, logical.inner.size, max_scale), logical))
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect::<Result<Vec<_>, CoreError>>()
    })?;

    let canvas = (
        (f64::from(region.inner.size.width) * max_scale) as u32,
        (f64::from(region.inner.size.height) * max_scale) as u32,
    );
    if let [(image, logical)] = images.as_slice()
        && logical.inner.position == region.inner.position
        && (image.width(), image.height()) == canvas
    {
        let (image, _) = images.into_iter().next().expect("one image");
        return Ok(DynamicImage::ImageRgba8(image.into_rgba8()));
    }
    let mut composite = DynamicImage::new_rgba8(canvas.0, canvas.1);
    for (image, logical) in images {
        let offset =
            |at: i32, origin: i32| ((f64::from(at) - f64::from(origin)) * max_scale) as i64;
        let x = offset(logical.inner.position.x, region.inner.position.x);
        let y = offset(logical.inner.position.y, region.inner.position.y);
        image::imageops::replace(&mut composite, &image, x, y);
    }
    Ok(composite)
}

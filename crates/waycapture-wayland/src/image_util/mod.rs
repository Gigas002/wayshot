//! Resizing captured output images for mixed-DPI compositing, delegating filter and size
//! selection to [`waycapture_core::resize_plan`].

use image::{DynamicImage, imageops::FilterType};
use waycapture_core::{ResizeFilter, Size, resize_plan};

#[cfg(test)]
mod tests;

fn to_image_filter(filter: ResizeFilter) -> FilterType {
    match filter {
        ResizeFilter::Triangle => FilterType::Triangle,
        ResizeFilter::CatmullRom => FilterType::CatmullRom,
        ResizeFilter::Lanczos3 => FilterType::Lanczos3,
    }
}

#[tracing::instrument(skip(image))]
pub(crate) fn resize_image_buffer(
    image: DynamicImage,
    logical_size: Size,
    max_scale: f64,
) -> DynamicImage {
    let image_size = Size {
        width: image.width(),
        height: image.height(),
    };
    let Some((target, filter)) = resize_plan(image_size, logical_size, max_scale) else {
        tracing::debug!("No scaling left to do");
        return image;
    };
    let filter = to_image_filter(filter);
    tracing::debug!(
        "Resizing image to {}x{} with {filter:?}",
        target.width,
        target.height
    );
    image::imageops::resize(&image, target.width, target.height, filter).into()
}

use super::*;
use crate::pixel::PixelFormat;
use crate::region::{Position, Region};
use crate::transform::Transform;

fn logical(x: i32, y: i32, width: u32, height: u32) -> LogicalRegion {
    LogicalRegion {
        inner: Region {
            position: Position { x, y },
            size: Size { width, height },
        },
    }
}

/// A frame of `width` x `height` opaque pixels of `rgb` (stored as Xbgr8888: R G B X),
/// showing `region`.
fn frame(width: u32, height: u32, rgb: [u8; 3], region: LogicalRegion) -> Frame<Vec<u8>> {
    let pixel = [rgb[0], rgb[1], rgb[2], 255];
    Frame {
        format: PixelFormat::Xbgr8888,
        size: Size { width, height },
        stride: width as usize * 4,
        transform: Transform::Normal,
        logical_region: region,
        crop: None,
        data: pixel.repeat((width * height) as usize),
    }
}

fn image(width: u32, height: u32) -> DynamicImage {
    DynamicImage::ImageRgba8(RgbaImage::new(width, height))
}

#[test]
fn no_scaling_needed_returns_same_size() {
    let resized = scale_up(image(4, 4), (4, 4).into(), 1.0);
    assert_eq!((resized.width(), resized.height()), (4, 4));
}

#[test]
fn large_scaling_left_uses_lanczos3_branch() {
    // image width 4, logical width 2 => scale 2.0; max_scale 4.0 => scaling_left 2.0 (>= threshold).
    let resized = scale_up(image(4, 4), (2, 2).into(), 4.0);
    assert_eq!((resized.width(), resized.height()), (8, 8));
}

#[test]
fn integer_dpi_uses_triangle_branch() {
    // image width 6, logical width 4 => scale 1.5; max_scale 2.0 (integer) => scaling_left 1.333.
    let resized = scale_up(image(6, 6), (4, 4).into(), 2.0);
    assert_eq!((resized.width(), resized.height()), (8, 8));
}

#[test]
fn non_integer_dpi_uses_catmull_rom_branch() {
    // image width 6, logical width 4 => scale 1.5; max_scale 1.75 (non-integer) => scaling_left 1.1666...
    let resized = scale_up(image(6, 6), (4, 4).into(), 1.75);
    assert_eq!((resized.width(), resized.height()), (7, 7));
}

#[test]
fn one_frame_covering_the_region_is_the_image() {
    let region = logical(0, 0, 2, 2);
    let out = compose(vec![frame(2, 2, [1, 2, 3], region)], region, 1.0).unwrap();
    assert_eq!((out.width(), out.height()), (2, 2));
    assert_eq!(out.to_rgba8().get_pixel(1, 1).0, [1, 2, 3, 255]);
}

#[test]
fn frames_side_by_side_are_placed_where_they_are() {
    let left = frame(2, 2, [255, 0, 0], logical(0, 0, 2, 2));
    let right = frame(2, 2, [0, 0, 255], logical(2, 0, 2, 2));
    let out = compose(vec![left, right], logical(0, 0, 4, 2), 1.0)
        .unwrap()
        .to_rgba8();
    assert_eq!((out.width(), out.height()), (4, 2));
    assert_eq!(out.get_pixel(1, 0).0, [255, 0, 0, 255]);
    assert_eq!(out.get_pixel(2, 1).0, [0, 0, 255, 255]);
}

#[test]
fn a_lower_scale_frame_is_scaled_up_and_gaps_stay_transparent() {
    // 2 x 2 logical at scale 1 next to a scale-2 output: the canvas is at scale 2.
    let low = frame(2, 2, [0, 255, 0], logical(0, 0, 2, 2));
    let out = compose(vec![low], logical(0, 0, 4, 2), 2.0)
        .unwrap()
        .to_rgba8();
    assert_eq!((out.width(), out.height()), (8, 4));
    assert_eq!(out.get_pixel(3, 3).0[1], 255, "scaled to 4 x 4");
    assert_eq!(out.get_pixel(6, 1).0[3], 0, "nothing captured there");
}

#[test]
fn no_frames_is_no_outputs() {
    let none: Vec<Frame<Vec<u8>>> = Vec::new();
    assert_eq!(
        compose(none, logical(0, 0, 1, 1), 1.0).unwrap_err(),
        CoreError::NoOutputs
    );
}

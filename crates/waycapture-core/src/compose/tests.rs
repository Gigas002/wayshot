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

/// Where the old per-pixel loop put source pixel (u, v) of a w x h frame:
/// the reference for every transform.
fn reference_position(t: Transform, u: u32, v: u32, w: u32, h: u32) -> (u32, u32) {
    use Transform as T;
    match t {
        T::Normal => (u, v),
        T::Rotate90 => (h - v - 1, u),
        T::Rotate180 => (w - u - 1, h - v - 1),
        T::Rotate270 => (v, w - u - 1),
        T::Flipped => (w - u - 1, v),
        T::Flipped90 => (v, u),
        T::Flipped180 => (u, h - v - 1),
        T::Flipped270 => (h - v - 1, w - u - 1),
    }
}

const TRANSFORMS: [Transform; 8] = [
    Transform::Normal,
    Transform::Rotate90,
    Transform::Rotate180,
    Transform::Rotate270,
    Transform::Flipped,
    Transform::Flipped90,
    Transform::Flipped180,
    Transform::Flipped270,
];

/// A frame whose pixels are all different, with `pad` unused bytes after
/// each row (a compositor may choose a stride larger than width * bpp).
fn numbered_frame(w: u32, h: u32, bpp: u32, pad: u32, transform: Transform) -> Frame<Vec<u8>> {
    let stride = w * bpp + pad;
    let mut data = vec![0; (stride * h) as usize];
    for v in 0..h {
        for u in 0..w {
            let at = (v * stride + u * bpp) as usize;
            let id = v * w + u;
            data[at] = id as u8;
            data[at + 1] = (id >> 8) as u8;
            data[at + 2] = 7;
            if bpp == 4 {
                data[at + 3] = 255;
            }
        }
        for p in 0..pad {
            data[(v * stride + w * bpp + p) as usize] = 0xEE; // padding garbage
        }
    }
    Frame {
        format: if bpp == 4 {
            PixelFormat::Xbgr8888
        } else {
            PixelFormat::Bgr888
        },
        size: Size {
            width: w,
            height: h,
        },
        stride: stride as usize,
        transform,
        logical_region: LogicalRegion::default(),
        crop: None,
        data,
    }
}

/// Every pixel lands where the per-pixel loop put it, for all transforms,
/// with and without row padding. With padding the loop read the padding
/// as pixels and ran past the image ("Image index (0, 1080) out of bounds
/// (1920, 1080)", waycrate/wayshot#458, then turned into an error).
#[test]
fn image_from_frame_honours_transform_and_stride() {
    use image::GenericImageView;
    let (w, h) = (5, 3);
    for bpp in [3, 4] {
        for pad in [0, 4, 9] {
            for t in TRANSFORMS {
                let image = numbered_frame(w, h, bpp, pad, t)
                    .into_image()
                    .unwrap_or_else(|e| panic!("bpp {bpp} pad {pad} {t:?}: {e}"));
                for v in 0..h {
                    for u in 0..w {
                        let (x, y) = reference_position(t, u, v, w, h);
                        let id = v * w + u;
                        let p = image.get_pixel(x, y).0;
                        assert_eq!(
                            (p[0], p[1], p[2]),
                            (id as u8, (id >> 8) as u8, 7),
                            "bpp {bpp} pad {pad} {t:?} at ({x}, {y})"
                        );
                    }
                }
            }
        }
    }
}

/// A crop (ext-image-copy returns whole outputs for regions) gives exactly
/// that part of the full image, for every transform, with row padding.
#[test]
fn image_from_frame_crop_matches_cropping_the_full_image() {
    let crop = Region {
        position: Position { x: 1, y: 1 },
        size: Size {
            width: 2,
            height: 1,
        },
    };
    for bpp in [3, 4] {
        for t in [
            Transform::Normal,
            Transform::Rotate90,
            Transform::Rotate180,
            Transform::Flipped270,
        ] {
            let full = numbered_frame(5, 3, bpp, 4, t).into_image().unwrap();
            let mut frame = numbered_frame(5, 3, bpp, 4, t);
            frame.crop = Some(crop);
            let cropped = frame.into_image().unwrap();
            let expected = full.crop_imm(1, 1, 2, 1);
            assert_eq!(cropped.as_bytes(), expected.as_bytes(), "bpp {bpp} {t:?}");
            assert_eq!((cropped.width(), cropped.height()), (2, 1));
        }
    }
}

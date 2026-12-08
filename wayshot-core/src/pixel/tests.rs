use super::*;
use crate::region::Position;

#[test]
fn convert_inplace_handles_all_formats() {
    let mut bgra = [10, 20, 30, 255, 40, 50, 60, 128];
    assert_eq!(
        convert_inplace(PixelFormat::Argb8888, &mut bgra),
        ColorFormat::Rgba8
    );
    assert_eq!(bgra, [30, 20, 10, 255, 60, 50, 40, 128]);

    let mut rgba = [1, 2, 3, 255];
    assert_eq!(
        convert_inplace(PixelFormat::Abgr8888, &mut rgba),
        ColorFormat::Rgba8
    );
    assert_eq!(rgba, [1, 2, 3, 255]);

    let packed: u32 = (1023 << 20) | (512 << 10);
    let mut bgr10 = packed.to_le_bytes();
    assert_eq!(
        convert_inplace(PixelFormat::Xbgr2101010, &mut bgr10),
        ColorFormat::Rgba8
    );
    assert_eq!(bgr10, [0, 128, 255, 255]);

    let mut bgr888 = [1, 2, 3];
    assert_eq!(
        convert_inplace(PixelFormat::Bgr888, &mut bgr888),
        ColorFormat::Rgb8
    );
    assert_eq!(bgr888, [1, 2, 3]);
}

#[test]
fn extract_frame_pixels_respects_padded_stride_and_crops() {
    // 2x2 RGBA with stride 12 (4 bytes padding per row).
    let data = [
        1, 0, 0, 255, 2, 0, 0, 255, 99, 99, 99, 99, // row 0
        3, 0, 0, 255, 4, 0, 0, 255, 88, 88, 88, 88, // row 1
    ];
    let size = Size {
        width: 2,
        height: 2,
    };
    let (out_size, pixels) =
        extract_frame_pixels(&data, size, 12, ColorFormat::Rgba8, Transform::Normal, None).unwrap();
    assert_eq!(out_size, size);
    assert_eq!(
        pixels,
        vec![
            1, 0, 0, 255, 2, 0, 0, 255, //
            3, 0, 0, 255, 4, 0, 0, 255
        ]
    );

    let crop = Region {
        position: Position { x: 1, y: 1 },
        size: Size {
            width: 1,
            height: 1,
        },
    };
    let (crop_size, cropped) = extract_frame_pixels(
        &data,
        size,
        12,
        ColorFormat::Rgba8,
        Transform::Normal,
        Some(crop),
    )
    .unwrap();
    assert_eq!(
        crop_size,
        Size {
            width: 1,
            height: 1
        }
    );
    assert_eq!(cropped, vec![4, 0, 0, 255]);

    // Rotated 90° + crop (bottom-left pixel (0,1) moves to (0,0), (1,1) moves to (0,1)).
    let (rot_crop_size, rot_cropped) = extract_frame_pixels(
        &data,
        size,
        12,
        ColorFormat::Rgba8,
        Transform::Rotate90,
        Some(Region {
            position: Position { x: 0, y: 0 },
            size: Size {
                width: 1,
                height: 1,
            },
        }),
    )
    .unwrap();
    assert_eq!(
        rot_crop_size,
        Size {
            width: 1,
            height: 1
        }
    );
    assert_eq!(rot_cropped, vec![3, 0, 0, 255]);
}

#[test]
fn extract_frame_pixels_rejects_short_buffer_and_oob_crop() {
    let size = Size {
        width: 2,
        height: 2,
    };
    assert_eq!(
        extract_frame_pixels(
            &[0; 8],
            size,
            8,
            ColorFormat::Rgba8,
            Transform::Normal,
            None
        ),
        Err(CoreError::BufferTooSmall)
    );
    assert_eq!(
        extract_frame_pixels(
            &[0; 16],
            size,
            8,
            ColorFormat::Rgba8,
            Transform::Normal,
            Some(Region {
                position: Position { x: 2, y: 0 },
                size: Size {
                    width: 1,
                    height: 1
                }
            })
        ),
        Err(CoreError::BufferTooSmall)
    );
}

#[test]
fn resize_plan_selects_filter_by_scale() {
    let img = Size {
        width: 1920,
        height: 1080,
    };
    assert_eq!(resize_plan(img, img, 1.0), None);
    assert_eq!(
        resize_plan(img, img, 2.0),
        Some((
            Size {
                width: 3840,
                height: 2160
            },
            ResizeFilter::Lanczos3
        ))
    );
    assert_eq!(
        resize_plan(
            Size {
                width: 2400,
                height: 1350
            },
            img,
            2.0
        )
        .unwrap()
        .1,
        ResizeFilter::Triangle
    );
    assert_eq!(
        resize_plan(img, img, 1.5).unwrap().1,
        ResizeFilter::CatmullRom
    );
}

#[test]
fn strip_opaque_alpha_strips_only_when_every_pixel_is_opaque() {
    assert_eq!(
        strip_opaque_alpha(&[10, 20, 30, 255, 40, 50, 60, 255]),
        Some(vec![10, 20, 30, 40, 50, 60])
    );
    assert_eq!(strip_opaque_alpha(&[10, 20, 30, 254]), None);
    assert_eq!(strip_opaque_alpha(&[10, 20, 30]), None);
}

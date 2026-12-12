use super::*;
use crate::region::Position;

/// A 2 x 1 Xrgb8888 frame (blue, then red, as the compositor stores them: B G R X), with
/// 4 padding bytes per row.
fn frame(transform: Transform, crop: Option<Region>) -> Frame<Vec<u8>> {
    Frame {
        format: PixelFormat::Xrgb8888,
        size: Size {
            width: 2,
            height: 1,
        },
        stride: 12,
        transform,
        logical_region: LogicalRegion::default(),
        crop,
        data: vec![255, 0, 0, 255, 0, 0, 255, 255, 9, 9, 9, 9],
    }
}

#[test]
fn a_frame_reads_as_packed_rgba() {
    let pixels = frame(Transform::Normal, None).into_pixels().unwrap();
    assert_eq!(pixels.color, ColorFormat::Rgba8);
    assert_eq!(
        pixels.size,
        Size {
            width: 2,
            height: 1
        }
    );
    assert_eq!(pixels.data, [0, 0, 255, 255, 255, 0, 0, 255]);
}

#[test]
fn a_turned_frame_reads_upright() {
    let pixels = frame(Transform::Rotate90, None).into_pixels().unwrap();
    assert_eq!(
        pixels.size,
        Size {
            width: 1,
            height: 2
        }
    );
}

#[test]
fn a_crop_keeps_its_part() {
    let crop = Region {
        position: Position { x: 1, y: 0 },
        size: Size {
            width: 1,
            height: 1,
        },
    };
    let pixels = frame(Transform::Normal, Some(crop)).into_pixels().unwrap();
    assert_eq!(pixels.data, [255, 0, 0, 255]);
}

#[test]
fn a_frame_shorter_than_its_size_is_an_error() {
    let mut short = frame(Transform::Normal, None);
    short.data.truncate(6);
    assert_eq!(short.into_pixels(), Err(CoreError::BufferTooSmall));
}

#[test]
fn reading_a_frame_leaves_its_memory_as_it_is() {
    let mut memory = frame(Transform::Normal, None).data;
    let before = memory.clone();
    let frame = Frame {
        format: PixelFormat::Xrgb8888,
        size: Size {
            width: 2,
            height: 1,
        },
        stride: 12,
        transform: Transform::Normal,
        logical_region: LogicalRegion::default(),
        crop: None,
        data: memory.as_mut_slice(),
    };
    let pixels = frame.into_pixels().unwrap();
    assert_eq!(pixels.data, [0, 0, 255, 255, 255, 0, 0, 255]);
    assert_eq!(memory, before);
}

#[test]
fn each_format_converts_to_its_color() {
    for format in [
        PixelFormat::Xrgb8888,
        PixelFormat::Argb8888,
        PixelFormat::Xbgr8888,
        PixelFormat::Abgr8888,
        PixelFormat::Xbgr2101010,
        PixelFormat::Abgr2101010,
        PixelFormat::Bgr888,
    ] {
        let mut data = vec![0; 12];
        assert_eq!(converted_color(format), convert_inplace(format, &mut data));
    }
}

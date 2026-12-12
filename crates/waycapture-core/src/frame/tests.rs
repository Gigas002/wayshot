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

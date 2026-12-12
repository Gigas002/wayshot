use super::*;

#[test]
fn a_packed_layout_has_no_padding() {
    assert_eq!(
        Layout::packed(10, 3, 4),
        Some(Layout {
            width: 10,
            height: 3,
            stride: 40,
            len: 120
        })
    );
}

#[test]
fn a_layout_keeps_the_compositors_stride() {
    let layout = Layout::with_stride(10, 3, 64).unwrap();
    assert_eq!((layout.stride, layout.len), (64, 192));
}

#[test]
fn a_layout_needs_a_positive_size_that_fits() {
    for (width, height) in [(0, 3), (3, 0), (-1, 3), (i32::MAX, 1), (1 << 20, 1 << 20)] {
        assert_eq!(Layout::packed(width, height, 4), None, "{width}x{height}");
    }
    assert_eq!(Layout::with_stride(10, 3, 0), None);
}

#[test]
fn every_pixel_format_has_its_shm_twin() {
    for format in [
        PixelFormat::Xbgr8888,
        PixelFormat::Abgr8888,
        PixelFormat::Xrgb8888,
        PixelFormat::Argb8888,
        PixelFormat::Xbgr2101010,
        PixelFormat::Abgr2101010,
        PixelFormat::Bgr888,
    ] {
        assert_eq!(
            format!("{:?}", shm_format(format)),
            format!("{format:?}"),
            "{format:?}"
        );
    }
}

#[test]
fn an_image_short_of_its_rows_has_no_layout() {
    let image = |len| Image {
        format: PixelFormat::Xrgb8888,
        width: 2,
        height: 2,
        stride: 8,
        data: &[0; 16][..len],
    };
    assert_eq!(image(16).layout(), Layout::with_stride(2, 2, 8));
    assert_eq!(image(15).layout(), None);
}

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
fn uploads_use_the_formats_every_compositor_has() {
    use wl_shm::Format;
    assert_eq!(
        upload_format(PixelFormat::Xrgb8888),
        Some((Format::Xrgb8888, false))
    );
    assert_eq!(
        upload_format(PixelFormat::Argb8888),
        Some((Format::Argb8888, false))
    );
    assert_eq!(
        upload_format(PixelFormat::Xbgr8888),
        Some((Format::Xrgb8888, true))
    );
    assert_eq!(
        upload_format(PixelFormat::Abgr8888),
        Some((Format::Argb8888, true))
    );
    assert_eq!(upload_format(PixelFormat::Bgr888), None);
}

#[test]
fn a_copy_swaps_red_and_blue_when_asked() {
    let data = [1, 2, 3, 4, 5, 6, 7, 8];
    let image = Image {
        format: PixelFormat::Xbgr8888,
        width: 2,
        height: 1,
        stride: 8,
        data: &data,
    };
    let layout = image.layout().unwrap();
    let mut to = [0; 8];
    image.copy_into(&layout, &mut to, true);
    assert_eq!(to, [3, 2, 1, 4, 7, 6, 5, 8]);
    image.copy_into(&layout, &mut to, false);
    assert_eq!(to, data);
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

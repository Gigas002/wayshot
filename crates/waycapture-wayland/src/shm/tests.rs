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

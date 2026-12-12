use super::*;

#[test]
fn the_32_bit_formats_are_their_drm_twins() {
    assert_eq!(pixel_format(4), Ok(PixelFormat::Xrgb8888));
    assert_eq!(pixel_format(6), Ok(PixelFormat::Argb8888));
    assert_eq!(pixel_format(16), Ok(PixelFormat::Xbgr8888));
    assert_eq!(pixel_format(18), Ok(PixelFormat::Abgr8888));
}

#[test]
fn other_formats_are_named() {
    // RGB888 (13): 24-bit, not sent for screenshots.
    assert_eq!(pixel_format(13), Err(Error::Format(13)));
}

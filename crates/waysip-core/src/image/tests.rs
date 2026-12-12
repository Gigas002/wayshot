use super::*;

#[test]
fn the_pixel_count_must_match_the_size() {
    assert!(Image::new(2, 1, vec![0, 0]).is_some());
    assert!(Image::new(2, 1, vec![0]).is_none());
    assert!(Image::new(0, 0, vec![]).is_none());
    assert!(Image::new(u32::MAX, u32::MAX, vec![]).is_none());
}

#[test]
fn rgba_is_premultiplied() {
    let image = Image::from_rgba(2, 1, &[255, 128, 0, 255, 255, 128, 0, 128]).unwrap();
    assert_eq!(image.pixels(), [0xffff8000, 0x80804000]);
    assert_eq!((image.width(), image.height()), (2, 1));
}

#[test]
fn rgba_must_be_whole_pixels() {
    assert!(Image::from_rgba(1, 1, &[0, 0, 0]).is_none());
    assert!(Image::from_rgba(1, 1, &[0, 0, 0, 0, 0]).is_none());
    assert!(Image::from_rgba(2, 1, &[0, 0, 0, 0]).is_none());
}

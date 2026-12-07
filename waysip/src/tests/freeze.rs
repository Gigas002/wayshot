use image::{DynamicImage, Rgba, RgbaImage};

use crate::freeze::to_image;

fn solid_image(width: u32, height: u32, pixel: [u8; 4]) -> DynamicImage {
    let buf = RgbaImage::from_fn(width, height, |_, _| Rgba(pixel));
    DynamicImage::ImageRgba8(buf)
}

#[test]
fn converts_opaque_image() {
    let image = to_image(solid_image(2, 2, [10, 20, 30, 255])).unwrap();
    assert_eq!((image.width(), image.height()), (2, 2));
    assert_eq!(image.pixels(), [0xff0a141e; 4]);
}

#[test]
fn zero_sized_image_returns_none() {
    assert!(to_image(solid_image(0, 0, [0, 0, 0, 0])).is_none());
}

#[test]
fn premultiplies_alpha() {
    let image = to_image(solid_image(1, 1, [200, 100, 50, 128])).unwrap();
    let [a, r, g, b] = image.pixels()[0].to_be_bytes().map(u32::from);
    assert_eq!(a, 128);
    assert_eq!(r, 200 * 128 / 255);
    assert_eq!(g, 100 * 128 / 255);
    assert_eq!(b, 50 * 128 / 255);
}

#[test]
fn converts_every_pixel_in_place() {
    let mut img = image::RgbImage::new(3, 2);
    for (i, p) in img.pixels_mut().enumerate() {
        *p = image::Rgb([i as u8 * 40, 100 + i as u8, 250 - i as u8]);
    }
    let image = to_image(DynamicImage::ImageRgb8(img.clone())).unwrap();
    for (x, y, p) in img.enumerate_pixels() {
        let [r, g, b] = p.0.map(u32::from);
        let px = image.pixels()[(y * 3 + x) as usize];
        assert_eq!(px, 0xff00_0000 | (r << 16) | (g << 8) | b, "{x},{y}");
    }
}

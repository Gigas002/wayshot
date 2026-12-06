use image::{DynamicImage, Rgba, RgbaImage};

use crate::freeze::image_to_argb_surface;

fn solid_image(width: u32, height: u32, pixel: [u8; 4]) -> DynamicImage {
    let buf = RgbaImage::from_fn(width, height, |_, _| Rgba(pixel));
    DynamicImage::ImageRgba8(buf)
}

#[test]
fn converts_opaque_image() {
    let img = solid_image(2, 2, [10, 20, 30, 255]);
    let surface = image_to_argb_surface(img).unwrap();
    assert_eq!(surface.width(), 2);
    assert_eq!(surface.height(), 2);
}

#[test]
fn zero_sized_image_returns_none() {
    let img = solid_image(0, 0, [0, 0, 0, 0]);
    assert!(image_to_argb_surface(img).is_none());
}

#[test]
fn premultiplies_alpha() {
    let img = solid_image(1, 1, [200, 100, 50, 128]);
    let mut surface = image_to_argb_surface(img).unwrap();
    let bytes = surface.data().unwrap();
    // cairo's ARgb32 stores native-endian premultiplied 0xAARRGGBB.
    let pixel = u32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let a = (pixel >> 24) & 0xff;
    let r = (pixel >> 16) & 0xff;
    let g = (pixel >> 8) & 0xff;
    let b = pixel & 0xff;
    assert_eq!(a, 128);
    assert_eq!(r, 200u32 * 128 / 255);
    assert_eq!(g, 100u32 * 128 / 255);
    assert_eq!(b, 50u32 * 128 / 255);
}

#[test]
fn converts_every_pixel_in_place() {
    let mut img = image::RgbImage::new(3, 2);
    for (i, p) in img.pixels_mut().enumerate() {
        *p = image::Rgb([i as u8 * 40, 100 + i as u8, 250 - i as u8]);
    }
    let mut surface = image_to_argb_surface(DynamicImage::ImageRgb8(img.clone())).unwrap();
    let stride = surface.stride() as usize;
    let data = surface.data().unwrap();
    for (x, y, p) in img.enumerate_pixels() {
        let i = y as usize * stride + x as usize * 4;
        let px = u32::from_ne_bytes(data[i..i + 4].try_into().unwrap());
        let [r, g, b] = p.0.map(u32::from);
        assert_eq!(px, 0xff00_0000 | (r << 16) | (g << 8) | b, "{x},{y}");
    }
}

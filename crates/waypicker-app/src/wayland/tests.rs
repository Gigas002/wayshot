use waycapture_core::ColorFormat;
use waypicker_core::Color;

use super::first_pixel;

#[test]
fn the_first_pixel_reads_both_layouts() {
    assert_eq!(
        first_pixel(ColorFormat::Rgb8, &[1, 2, 3, 4, 5, 6]),
        Some(Color::from([1, 2, 3, 255]))
    );
    assert_eq!(
        first_pixel(ColorFormat::Rgba8, &[1, 2, 3, 4, 5]),
        Some(Color::from([1, 2, 3, 4]))
    );
}

#[test]
fn too_little_data_is_no_pixel() {
    assert_eq!(first_pixel(ColorFormat::Rgb8, &[1, 2]), None);
    assert_eq!(first_pixel(ColorFormat::Rgba8, &[1, 2, 3]), None);
}

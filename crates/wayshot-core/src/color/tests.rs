use super::*;

#[test]
fn rgb_to_hsl_covers_primaries_and_grays() {
    assert_eq!(rgb_to_hsl(0, 0, 0), (0, 0, 0));
    assert_eq!(rgb_to_hsl(255, 255, 255), (0, 0, 100));
    assert_eq!(rgb_to_hsl(255, 0, 0), (0, 100, 50));
    assert_eq!(rgb_to_hsl(0, 255, 0), (120, 100, 50));
    assert_eq!(rgb_to_hsl(0, 0, 255), (240, 100, 50));
    assert_eq!(rgb_to_hsl(128, 128, 128).1, 0);
    assert_eq!(rgb_to_hsl(128, 128, 128).2, 50);
}

#[test]
fn format_pixel_matches_every_output_format() {
    let px = [255, 0, 128, 255];
    assert_eq!(format_pixel(px, ColorOutput::Hex), "#ff0080");
    assert_eq!(format_pixel(px, ColorOutput::HexAlpha), "#ff0080ff");
    assert_eq!(format_pixel(px, ColorOutput::Rgb), "rgb(255, 0, 128)");
    assert_eq!(
        format_pixel(px, ColorOutput::Rgba),
        "rgba(255, 0, 128, 1.00)"
    );
    assert_eq!(
        format_pixel([255, 0, 0, 255], ColorOutput::Hsl),
        "hsl(0, 100%, 50%)"
    );
    let plain = format_pixel(px, ColorOutput::Plain);
    assert!(plain.contains("RGBA       : R:255, G:0, B:128, A:255"));
    assert!(plain.contains("16hex      : #ff0080ff"));
}

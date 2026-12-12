use super::*;

fn hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    Color::from([r, g, b, 255]).hsl()
}

#[test]
fn hsl_covers_primaries_and_grays() {
    assert_eq!(hsl(0, 0, 0), (0, 0, 0));
    assert_eq!(hsl(255, 255, 255), (0, 0, 100));
    assert_eq!(hsl(255, 0, 0), (0, 100, 50));
    assert_eq!(hsl(0, 255, 0), (120, 100, 50));
    assert_eq!(hsl(0, 0, 255), (240, 100, 50));
    assert_eq!(hsl(128, 128, 128).1, 0);
    assert_eq!(hsl(128, 128, 128).2, 50);
}

#[test]
fn format_matches_every_output_format() {
    let px = Color::from([255, 0, 128, 255]);
    assert_eq!(px.format(ColorOutput::Hex), "#ff0080");
    assert_eq!(px.format(ColorOutput::HexAlpha), "#ff0080ff");
    assert_eq!(px.format(ColorOutput::Rgb), "rgb(255, 0, 128)");
    assert_eq!(px.format(ColorOutput::Rgba), "rgba(255, 0, 128, 1.00)");
    assert_eq!(
        Color::from([255, 0, 0, 255]).format(ColorOutput::Hsl),
        "hsl(0, 100%, 50%)"
    );
    let plain = px.format(ColorOutput::Plain);
    assert!(plain.contains("RGBA       : R:255, G:0, B:128, A:255"));
    assert!(plain.contains("16hex      : #ff0080ff"));
}

#[test]
fn format_names_round_trip_and_unknown_ones_are_named() {
    for format in ColorOutput::ALL {
        assert_eq!(format.name().parse::<ColorOutput>(), Ok(format));
        assert_eq!(format.to_string(), format.name());
    }
    let err = "hex-alpha".parse::<ColorOutput>().unwrap_err();
    assert!(err.to_string().contains("'hex-alpha'"), "{err}");
}

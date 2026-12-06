use super::*;

#[test]
fn the_default_colour_is_half_black() {
    let c = Color::default();
    assert_eq!((c.r, c.g, c.b, c.a), (0.0, 0.0, 0.0, 0.5));
}

#[test]
fn the_default_style() {
    let s = Style::default();
    assert_eq!(s.font_size, 12);
    assert_eq!(s.font_name, "Sans");
    assert_eq!(s.border_weight, 1.0);
    assert_eq!(s.background_color, s.box_color);
    assert_eq!(s.foreground_color.a, 0.0);
    assert_eq!(s.border_text_color.a, 1.0);
}

#[test]
fn hex_with_or_without_a_hash() {
    let c = Color::hex_to_color("#66666680".to_string()).unwrap();
    assert_eq!((c.r, c.g, c.b), (0.4, 0.4, 0.4));
    assert!((c.a - 128.0 / 255.0).abs() < 1e-12);
    let c = Color::hex_to_color("000000ff".to_string()).unwrap();
    assert_eq!((c.r, c.g, c.b, c.a), (0.0, 0.0, 0.0, 1.0));
    let c = Color::hex_to_color("#ffffffff".to_string()).unwrap();
    assert_eq!((c.r, c.g, c.b, c.a), (1.0, 1.0, 1.0, 1.0));
}

#[test]
fn hex_needs_eight_hex_digits() {
    for bad in ["#fff", "#zzzzzzzz", "#+fffffff", "#ffffffffff", "ffé00000"] {
        let err = Color::hex_to_color(bad.to_string()).unwrap_err();
        assert!(matches!(err, ColorError::InvalidColorFormat(_)), "{bad}");
    }
    assert_eq!(
        Color::hex_to_color("nothex".to_string())
            .unwrap_err()
            .to_string(),
        "Invalid color format `nothex`, expected `#rrggbbaa/rrggbbaa`"
    );
}

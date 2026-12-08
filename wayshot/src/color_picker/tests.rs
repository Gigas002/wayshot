use super::write_color;
use crate::cli::ColorFormat;

#[test]
fn write_color_formats_every_color_format() {
    let pixel = [255, 0, 0, 255];

    let render = |fmt| {
        let mut buf = Vec::new();
        write_color(pixel, fmt, &mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    };

    assert_eq!(render(ColorFormat::Hex), "#ff0000\n");
    assert_eq!(render(ColorFormat::HexAlpha), "#ff0000ff\n");
    assert_eq!(render(ColorFormat::Rgb), "rgb(255, 0, 0)\n");
    assert_eq!(render(ColorFormat::Rgba), "rgba(255, 0, 0, 1.00)\n");
    assert_eq!(render(ColorFormat::Hsl), "hsl(0, 100%, 50%)\n");
    let plain = render(ColorFormat::Plain);
    assert!(plain.contains("R:255, G:0, B:0, A:255"));
    assert!(plain.contains("#ff0000ff"));
}

use super::*;

#[test]
fn single_pixel_colours_are_premultiplied_u32s() {
    let half_red = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 0.5,
    };
    let [r, g, b, a] = premultiplied(half_red);
    assert_eq!((g, b), (0, 0));
    assert_eq!(r, a);
    assert_eq!(a, (f64::from(u32::MAX) * 0.5).round() as u32);
    let opaque_white = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    assert_eq!(premultiplied(opaque_white), [u32::MAX; 4]);
}

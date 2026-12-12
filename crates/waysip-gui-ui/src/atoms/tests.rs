use super::*;
use crate::canvas::{opaque, test_canvas};
use waysip_core::Style;

#[test]
fn the_backdrop_replaces_what_is_there() {
    let canvas = test_canvas((4, 4), 1, Style::default(), None);
    let clear = Color {
        a: 0.0,
        ..Color::default()
    };
    canvas.render_region([0, 0, 4, 4], true, |ctx, _| {
        backdrop(ctx, None, clear, (4, 4));
    });
    assert_eq!(canvas.pixel(2, 2), 0, "not blended over");
}

#[test]
fn a_handle_is_a_disc_with_an_opaque_outline() {
    let canvas = test_canvas((40, 40), 1, Style::default(), None);
    let half_blue = Color {
        b: 1.0,
        a: 0.5,
        ..Color::default()
    };
    canvas.render_region([0, 0, 40, 40], true, |ctx, _| {
        handle(ctx, (20.0, 20.0), 8.0, opaque(1.0, 0.0, 0.0), half_blue);
    });
    assert_eq!(canvas.pixel(20, 20) & 0x00ffffff, 0xff0000, "red inside");
    // The 1.5 px outline straddles pixel rows: mostly blue, nearly opaque.
    let [a, r, _, b] = canvas.pixel(20, 12).to_be_bytes();
    assert!(a > 0xf0 && b > 0xc0 && r < 0x40, "the outline, opaque blue");
    assert_eq!(
        canvas.pixel(2, 2),
        0x80333333,
        "the backdrop outside (premultiplied)"
    );
}

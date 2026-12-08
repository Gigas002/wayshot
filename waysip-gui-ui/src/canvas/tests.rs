use vello_cpu::kurbo::Rect;

use super::*;
use crate::atoms::{BLEND_COPY, set_color};

const BLUE: u32 = 0xff0000ff;

fn blue_style() -> Style {
    Style {
        background_color: opaque(0.0, 0.0, 1.0),
        ..Style::default()
    }
}

#[test]
fn it_starts_painted_with_the_backdrop() {
    let canvas = test_canvas((20, 10), 1, blue_style(), None);
    assert_eq!(canvas.count([0, 0, 20, 10], |px| px == BLUE), 200);
}

#[test]
fn the_buffer_must_hold_the_pixels() {
    let err = Canvas::new(vec![0u8; 20 * 4 * 9], (20, 10), 1, Style::default(), None).unwrap_err();
    assert_eq!(
        err.to_string(),
        "a 20x10 canvas needs 800 bytes, the buffer has 720"
    );
    assert!(Canvas::new(vec![0u8; 8], (-1, 1), 1, Style::default(), None).is_err());
    assert_eq!(Canvas::stride(20), Some(80));
    assert_eq!(Canvas::stride(-1), None);
}

/// At scale 2 the buffer has twice the pixels each way and drawing stays in logical
/// coordinates: a 1x1 logical square covers 2x2 pixels.
#[test]
fn drawing_is_scaled_to_the_buffer() {
    let canvas = test_canvas((20, 20), 2, Style::default(), None);
    canvas.render_region([0, 0, 20, 20], true, |ctx, _| {
        ctx.set_blend_mode(BLEND_COPY);
        set_color(ctx, opaque(1.0, 0.0, 0.0));
        ctx.fill_rect(&Rect::new(5.0, 5.0, 6.0, 6.0));
    });
    for (x, y) in [(10, 10), (11, 11)] {
        assert_eq!(canvas.pixel(x, y), 0xffff0000, "{x},{y}");
    }
    assert_ne!(canvas.pixel(12, 12), 0xffff0000);
    assert_ne!(canvas.pixel(9, 9), 0xffff0000);
}

#[test]
fn a_backdrop_shows_dimmed_and_scaled_to_the_output() {
    // A 2x2 red screenshot behind a 4x4 output, under a transparent dim: stretched over it.
    let red = Image::new(2, 2, vec![0xffff0000; 4]).unwrap();
    let style = Style {
        background_color: waysip_core::Color {
            a: 0.0,
            ..Default::default()
        },
        ..Style::default()
    };
    let canvas = test_canvas((4, 4), 1, style, Some(&red));
    assert_eq!(canvas.count([1, 1, 3, 3], |px| px == 0xffff0000), 4);
    assert_eq!(
        canvas.count([0, 0, 4, 4], |px| px >> 24 > 0 && px & 0xffff == 0),
        16
    );

    // Dimmed by half-opaque black.
    let style = Style {
        background_color: waysip_core::Color::default(),
        ..Style::default()
    };
    let canvas = test_canvas((4, 4), 1, style, Some(&red));
    assert_eq!(canvas.pixel(1, 1), 0xff7f0000);
}

/// An out-of-range font size is clamped to a finite pixel size rather than overflowing.
#[test]
fn extreme_font_size_is_clamped() {
    assert!(font_size_px(i32::MAX).is_finite());
    assert!(font_size_px(i32::MIN) > 0.0);
    let style = Style {
        font_size: i32::MAX,
        ..Style::default()
    };
    let canvas = test_canvas((20, 20), 1, style, None);
    let (w, h) = canvas.measure_label("10x10");
    assert!(w > 0 && h > 0);
}

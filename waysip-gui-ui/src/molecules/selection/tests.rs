use super::*;
use crate::canvas::{opaque, test_canvas};
use waysip_core::{Image, Style};

const BLUE: u32 = 0xff0000ff;
const RED: u32 = 0xffff0000;

fn style() -> Style {
    Style {
        background_color: opaque(0.0, 0.0, 1.0),
        border_text_color: opaque(1.0, 1.0, 1.0),
        box_color: opaque(1.0, 0.0, 0.0),
        ..Style::default()
    }
}

fn frame(selection: [f64; 4]) -> Frame<'static> {
    Frame {
        size: (200, 200),
        clip: None,
        boxes: &[],
        selection,
        handles: false,
        label: None,
    }
}

#[test]
fn the_selection_clears_the_backdrop_inside_its_border() {
    // A 2 px border covers whole pixels: 49 and 50.
    let style = Style {
        border_weight: 2.0,
        ..style()
    };
    let canvas = test_canvas((200, 200), 1, style, None);
    canvas
        .draw_frame(&frame([50.0, 50.0, 150.0, 100.0]))
        .unwrap();
    assert_eq!(
        canvas.pixel(100, 75),
        0,
        "the fill (transparent) replaces the backdrop"
    );
    assert_eq!(canvas.pixel(100, 50), 0xffffffff, "the border");
    assert_eq!(canvas.pixel(100, 120), BLUE, "the backdrop");
}

/// Predefined boxes were drawn with the height `end_x - start_y` and the width measured
/// from an output-relative edge to an absolute one, so a 40x20 box came out much taller.
#[test]
fn boxes_are_drawn_at_their_size() {
    let canvas = test_canvas((200, 200), 1, style(), None);
    let boxes = [[20.0, 10.0, 40.0, 20.0]];
    let frame = Frame {
        boxes: &boxes,
        ..frame([170.0, 170.0, 170.0, 170.0])
    };
    canvas.draw_frame(&frame).unwrap();
    assert_eq!(canvas.pixel(40, 20), RED, "inside the box");
    assert_ne!(canvas.pixel(40, 40), RED, "below the box");
    assert_ne!(canvas.pixel(70, 20), RED, "right of the box");
}

#[test]
fn the_label_stays_on_the_surface() {
    // Room below-right: 10 px from the corner.
    assert_eq!(
        label_origin([10.0, 10.0, 50.0, 50.0], (40, 12), (200, 200)),
        (60.0, 60.0)
    );
    // At the bottom-right edge: pulled back in.
    assert_eq!(
        label_origin([150.0, 150.0, 199.0, 199.0], (40, 12), (200, 200)),
        (158.0, 186.0)
    );
    // Wider than the surface: pinned to the left edge.
    assert_eq!(
        label_origin([0.0, 0.0, 10.0, 10.0], (400, 12), (200, 200)),
        (0.0, 20.0)
    );
}

/// A label drawn in one frame is cleared by the next frame whose repaint area covers it.
#[test]
fn a_label_is_drawn_and_cleared_by_the_repaint() {
    let canvas = test_canvas((200, 200), 1, style(), None);
    let text = "150,150, 40x40";
    let (tw, th) = canvas.measure_label(text);
    assert!(tw > 0 && th > 0);
    let at = label_origin([150.0, 150.0, 190.0, 190.0], (tw, th), (200, 200));
    let first = Frame {
        label: Some(Label { text, at }),
        ..frame([150.0, 150.0, 190.0, 190.0])
    };
    canvas.draw_frame(&first).unwrap();
    // Left of the selection, in the band the label is pulled into.
    let band = [0, 150, 147, 200];
    assert!(canvas.count(band, |px| px != BLUE) > 0);

    let second = Frame {
        clip: Some([0, 0, 200, 200]),
        ..frame([10.0, 10.0, 30.0, 30.0])
    };
    canvas.draw_frame(&second).unwrap();
    assert_eq!(canvas.count(band, |px| px != BLUE), 0);

    // A repaint area away from it leaves it.
    canvas.draw_frame(&first).unwrap();
    let third = Frame {
        clip: Some([0, 0, 40, 40]),
        ..frame([10.0, 10.0, 30.0, 30.0])
    };
    canvas.draw_frame(&third).unwrap();
    assert!(canvas.count(band, |px| px != BLUE) > 0);
}

#[test]
fn handles_show_at_the_four_corners_when_editing() {
    let canvas = test_canvas((200, 200), 1, style(), None);
    let editing = Frame {
        handles: true,
        ..frame([50.0, 50.0, 150.0, 100.0])
    };
    canvas.draw_frame(&editing).unwrap();
    for (x, y) in [(50, 50), (150, 50), (50, 100), (150, 100)] {
        assert_eq!(canvas.pixel(x, y), 0xffffffff, "{x},{y}");
        assert_eq!(canvas.pixel(x + 2, y + 2), 0xffffffff, "{x},{y}: a disc");
    }
    canvas
        .draw_frame(&frame([50.0, 50.0, 150.0, 100.0]))
        .unwrap();
    assert_eq!(canvas.pixel(52, 52), 0, "no handles: the fill");
}

#[test]
fn a_frozen_screenshot_shows_undimmed_inside_the_selection() {
    let red = Image::new(200, 200, vec![RED; 200 * 200]).unwrap();
    let style = Style {
        background_color: waysip_core::Color::default(),
        foreground_color: waysip_core::Color {
            a: 0.0,
            ..Default::default()
        },
        ..Style::default()
    };
    let canvas = test_canvas((200, 200), 1, style, Some(&red));
    canvas
        .draw_frame(&frame([50.0, 50.0, 150.0, 100.0]))
        .unwrap();
    assert_eq!(canvas.pixel(100, 75), RED, "inside");
    assert_eq!(canvas.pixel(10, 10), 0xff7f0000, "outside, dimmed");
}

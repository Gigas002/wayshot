use super::*;
use crate::canvas::{opaque, test_canvas};
use waysip_core::{Color, Style};

const BLUE: u32 = 0xff0000ff;
const GREEN: u32 = 0xff00ff00;
const WHITE: u32 = 0xffffffff;

fn panel(selected: bool) -> Panel<'static> {
    Panel {
        size: (300, 120),
        selected,
        name: "HEADLESS-1",
        description: "A monitor",
        position: (0, 0),
    }
}

fn style() -> Style {
    Style {
        background_color: opaque(0.0, 0.0, 1.0),
        foreground_color: opaque(0.0, 1.0, 0.0),
        border_text_color: opaque(1.0, 1.0, 1.0),
        ..Style::default()
    }
}

#[test]
fn the_selected_output_shows_its_name_over_a_box() {
    // The default fill is transparent: the box shows under the text.
    let clear = Style {
        foreground_color: Color {
            a: 0.0,
            ..Color::default()
        },
        ..style()
    };
    let canvas = test_canvas((300, 120), 1, clear, None);
    canvas.draw_panel(&panel(true)).unwrap();
    assert_eq!(canvas.pixel(2, 2), 0, "the selection's fill");
    assert_eq!(canvas.pixel(6, 56), BLUE, "the box, under the text");
    assert!(
        canvas.count([10, 60, 200, 100], |px| px == WHITE) > 0,
        "the text"
    );
    assert_eq!(canvas.pixel(290, 110), 0);

    // An opaque fill hides the box: it goes under what is there.
    let canvas = test_canvas((300, 120), 1, style(), None);
    canvas.draw_panel(&panel(true)).unwrap();
    assert_eq!(canvas.pixel(6, 56), GREEN);
}

#[test]
fn other_outputs_show_the_backdrop() {
    let canvas = test_canvas((300, 120), 1, style(), None);
    canvas.draw_panel(&panel(true)).unwrap();
    canvas.draw_panel(&panel(false)).unwrap();
    assert_eq!(canvas.count([0, 0, 300, 120], |px| px == BLUE), 300 * 120);
}

use super::*;
use waysip_core::{Color, Style};

fn canvas(size: (i32, i32)) -> Canvas {
    let style = Style {
        background_color: Color {
            r: 0.0,
            g: 0.0,
            b: 1.0,
            a: 1.0,
        },
        ..Style::default()
    };
    let len = Canvas::stride(size.0).unwrap() as usize * size.1 as usize;
    Canvas::new(vec![0u8; len], size, 1, style, None).unwrap()
}

#[test]
fn a_frame_and_a_panel_draw() {
    let c = canvas((100, 100));
    let frame = OutputView::Frame {
        size: (100, 100),
        clip: Some([0, 0, 50, 50]),
        boxes: vec![[1.0, 1.0, 5.0, 5.0]],
        selection: [10.0, 10.0, 40.0, 40.0],
        handles: true,
        label: Some(("10,10, 30x30".to_string(), (45.0, 45.0))),
        damage: [0, 0, 50, 50],
    };
    draw(&c, &frame).unwrap();
    let panel = OutputView::Panel {
        size: (100, 100),
        selected: true,
        name: "A".to_string(),
        description: "B".to_string(),
        position: (0, 0),
    };
    draw(&c, &panel).unwrap();
}

use super::*;
use waysip_core::Style;

fn opaque(r: f64, g: f64, b: f64) -> Color {
    Color { r, g, b, a: 1.0 }
}

fn style() -> Style {
    Style {
        background_color: opaque(0.0, 0.0, 1.0),
        foreground_color: Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        },
        border_text_color: opaque(1.0, 0.0, 0.0),
        box_color: opaque(0.0, 1.0, 0.0),
        border_weight: 2.0,
        ..Style::default()
    }
}

fn frame(boxes: Vec<[f64; 4]>, handles: bool, label: bool) -> OutputView {
    OutputView::Frame {
        size: (100, 100),
        boxes,
        selection: [40.0, 40.0, 10.0, 10.0],
        handles,
        label: label.then(|| ("10,10, 30x30".to_string(), (45.0, 45.0))),
    }
}

/// The colour `solids` show at `(x, y)`: none where the desktop shows through.
fn at(solids: &[Solid], (x, y): (i32, i32)) -> Option<Color> {
    let hits: Vec<_> = solids
        .iter()
        .filter(|s| {
            (s.rect.x..s.rect.x + s.rect.width).contains(&x)
                && (s.rect.y..s.rect.y + s.rect.height).contains(&y)
        })
        .collect();
    assert!(hits.len() <= 1, "({x}, {y}) covered twice");
    hits.first().map(|s| s.color)
}

#[test]
fn a_frame_is_the_backdrop_around_a_clear_selection_with_its_border() {
    let s = style();
    let solids = solids(&frame(vec![], false, false), &s);
    assert_eq!(at(&solids, (0, 0)), Some(s.background_color));
    assert_eq!(at(&solids, (99, 99)), Some(s.background_color));
    assert_eq!(
        at(&solids, (10, 25)),
        Some(s.border_text_color),
        "the border"
    );
    assert_eq!(
        at(&solids, (9, 25)),
        Some(s.border_text_color),
        "half outside"
    );
    assert_eq!(at(&solids, (8, 25)), Some(s.background_color));
    assert_eq!(
        at(&solids, (25, 25)),
        None,
        "the clear selection shows the desktop"
    );
}

#[test]
fn boxes_replace_the_backdrop_and_the_selection_replaces_them() {
    let s = style();
    let solids = solids(
        &frame(
            vec![[60.0, 60.0, 20.0, 20.0], [30.0, 30.0, 30.0, 30.0]],
            false,
            false,
        ),
        &s,
    );
    assert_eq!(at(&solids, (70, 70)), Some(s.box_color));
    assert_eq!(at(&solids, (59, 70)), Some(s.box_color), "its outline");
    assert_eq!(at(&solids, (50, 50)), Some(s.box_color));
    assert_eq!(at(&solids, (35, 35)), None, "under the selection");
}

#[test]
fn an_empty_selection_shows_only_the_backdrop() {
    let s = style();
    let empty = OutputView::Frame {
        size: (100, 100),
        boxes: vec![],
        selection: [20.0, 20.0, 20.0, 20.0],
        handles: false,
        label: None,
    };
    let solids = solids(&empty, &s);
    assert_eq!(solids.len(), 1);
    assert_eq!(at(&solids, (20, 20)), Some(s.background_color));
}

#[test]
fn handles_go_on_the_corners_and_the_label_at_its_place() {
    let s = style();
    let placed = sprites(&frame(vec![], true, true), &s, 1.0).unwrap();
    assert_eq!(placed.len(), 5);
    let handle = &placed[0].0;
    let corners: Vec<_> = placed[..4]
        .iter()
        .map(|(_, at)| (at.0 - handle.offset.0, at.1 - handle.offset.1))
        .collect();
    assert_eq!(corners, [(40, 40), (10, 40), (40, 10), (10, 10)]);
    let (label, at) = &placed[4];
    assert_eq!((at.0 - label.offset.0, at.1 - label.offset.1), (45, 45));
}

#[test]
fn a_panel_draws_on_the_canvas_and_has_no_parts() {
    let len = Canvas::stride(100).unwrap() as usize * 100;
    let canvas = Canvas::new(vec![0u8; len], (100, 100), 1.0, style()).unwrap();
    let panel = OutputView::Panel {
        size: (100, 100),
        selected: true,
        name: "A".to_string(),
        description: "B".to_string(),
        position: (0, 0),
    };
    draw_panel(&canvas, &panel).unwrap();
    assert!(solids(&panel, &style()).is_empty());
    assert!(sprites(&panel, &style(), 1.0).unwrap().is_empty());
}

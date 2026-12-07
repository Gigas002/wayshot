use super::*;
use crate::testing::output;

fn at(x: f64, y: f64) -> Position<f64> {
    Position { x, y }
}

fn area(start: Position<f64>, end: Position<f64>) -> Area<'static> {
    Area {
        start,
        end,
        boxes: &[],
        label: true,
        handles: false,
        redraw_all: false,
    }
}

/// 8 px a character, 12 px high.
fn measure(text: &str) -> (i32, i32) {
    (text.len() as i32 * 8, 12)
}

/// The label showed the drag's start corner and signed size ("500,500, -200x-100" for a
/// drag up-left) while waysip printed "300,400 200x100".
#[test]
fn the_label_says_what_waysip_prints() {
    assert_eq!(
        label_text(at(500.0, 500.0), at(300.0, 400.0)),
        "300,400, 200x100"
    );
    assert_eq!(
        label_text(at(500.0, 500.0), at(700.5, 650.0)),
        "500,500, 200x150"
    );
}

#[test]
fn a_frame_repaints_the_rectangle_and_label_with_what_was_painted_before() {
    let out = output("A", (0, 0), (200, 200), 1);
    let style = Style::default();
    let (view, region) = frame(
        &out,
        &area(at(10.0, 10.0), at(50.0, 40.0)),
        &style,
        None,
        measure,
    );
    // Border margin 3; the label "10,10, 40x30" (96 x 12) at (60, 50), 2 px around.
    assert_eq!(region, [7.0, 7.0, 158.0, 64.0]);
    let OutputView::Frame {
        clip,
        selection,
        label,
        damage,
        ..
    } = &view
    else {
        panic!("{view:?}")
    };
    assert_eq!(*selection, [10.0, 10.0, 50.0, 40.0]);
    assert_eq!(
        label.as_ref().unwrap(),
        &("10,10, 40x30".to_string(), (60.0, 50.0))
    );
    assert_eq!(*clip, Some([7, 7, 151, 57]));
    assert_eq!(*damage, [7, 7, 151, 57]);

    // The next frame repaints the old region too.
    let (view, _) = frame(
        &out,
        &area(at(100.0, 100.0), at(110.0, 110.0)),
        &style,
        Some(region),
        measure,
    );
    assert_eq!(view.damage()[..2], [7, 7]);
}

#[test]
fn the_first_frame_repaints_everything() {
    let out = output("A", (0, 0), (200, 100), 1);
    let first = Area {
        redraw_all: true,
        ..area(at(10.0, 10.0), at(20.0, 20.0))
    };
    let (view, _) = frame(&out, &first, &Style::default(), None, measure);
    let OutputView::Frame { clip, damage, .. } = view else {
        panic!()
    };
    assert_eq!(clip, None);
    assert_eq!(damage, [0, 0, 200, 100]);
}

#[test]
fn the_repaint_stays_on_the_surface() {
    let out = output("A", (0, 0), (100, 100), 1);
    let (view, _) = frame(
        &out,
        &area(at(-50.0, -50.0), at(150.5, 150.5)),
        &Style::default(),
        None,
        measure,
    );
    assert_eq!(view.damage(), [0, 0, 100, 100]);
}

#[test]
fn another_output_draws_the_same_selection_in_its_coordinates_without_the_label() {
    let b = output("B", (1280, 0), (640, 360), 2);
    let boxes = [BoxInfo::get_box_from_str("1300,10 40x20").unwrap()];
    let a = Area {
        boxes: &boxes,
        ..area(at(1000.0, 100.0), at(1500.0, 300.0))
    };
    let (view, _) = frame(&b, &a, &Style::default(), None, measure);
    let OutputView::Frame {
        selection,
        boxes,
        label,
        size,
        ..
    } = view
    else {
        panic!()
    };
    assert_eq!(size, (640, 360));
    assert_eq!(selection, [-280.0, 100.0, 220.0, 300.0]);
    assert_eq!(boxes, [[20.0, 10.0, 40.0, 20.0]]);
    assert!(label.is_some(), "the bottom-right corner is on B");

    let a_out = output("A", (0, 0), (1280, 720), 1);
    let (view, _) = frame(&a_out, &a, &Style::default(), None, measure);
    let OutputView::Frame { label, .. } = view else {
        panic!()
    };
    assert_eq!(label, None, "not on A");
}

#[test]
fn handles_widen_what_is_repainted() {
    let out = output("A", (0, 0), (200, 200), 1);
    let plain = Area {
        label: false,
        ..area(at(50.0, 50.0), at(100.0, 100.0))
    };
    let editing = Area {
        handles: true,
        ..plain
    };
    let (_, r1) = frame(&out, &plain, &Style::default(), None, measure);
    let (_, r2) = frame(&out, &editing, &Style::default(), None, measure);
    assert_eq!(r1, [47.0, 47.0, 103.0, 103.0]);
    assert_eq!(r2, [43.0, 43.0, 107.0, 107.0]);
}

#[test]
fn a_panel_is_its_output_with_a_name() {
    let a = output("A", (0, 0), (1280, 720), 1);
    let b = output("B", (1280, 0), (640, 360), 2);
    let view = panel(&b, true, &a);
    assert_eq!(
        view,
        OutputView::Panel {
            size: (640, 360),
            selected: true,
            name: "A".to_string(),
            description: "A monitor".to_string(),
            position: (1280, 0),
        }
    );
    assert_eq!(view.damage(), [0, 0, 640, 360]);
}

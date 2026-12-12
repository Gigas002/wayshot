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
fn a_frame_has_the_rectangle_and_the_label_below_right_of_it() {
    let out = output("A", (0, 0), (200, 200), 1);
    let view = frame(&out, &area(at(10.0, 10.0), at(50.0, 40.0)), measure);
    let OutputView::Frame {
        selection, label, ..
    } = &view
    else {
        panic!("{view:?}")
    };
    assert_eq!(*selection, [10.0, 10.0, 50.0, 40.0]);
    // The label "10,10, 40x30" (96 x 12), 10 px below-right.
    assert_eq!(
        label.as_ref().unwrap(),
        &("10,10, 40x30".to_string(), (60.0, 50.0))
    );
}

#[test]
fn another_output_draws_the_same_selection_in_its_coordinates_without_the_label() {
    let b = output("B", (1280, 0), (640, 360), 2);
    let boxes = [BoxInfo::get_box_from_str("1300,10 40x20").unwrap()];
    let a = Area {
        boxes: &boxes,
        ..area(at(1000.0, 100.0), at(1500.0, 300.0))
    };
    let view = frame(&b, &a, measure);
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
    let view = frame(&a_out, &a, measure);
    let OutputView::Frame { label, .. } = view else {
        panic!()
    };
    assert_eq!(label, None, "not on A");
}

#[test]
fn a_panel_is_its_output() {
    let b = output("B", (1280, 0), (640, 360), 2);
    let view = panel(&b, true);
    assert_eq!(
        view,
        OutputView::Panel {
            size: (640, 360),
            selected: true,
            name: "B".to_string(),
            description: "B monitor".to_string(),
            position: (1280, 0),
        }
    );
}

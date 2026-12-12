use super::*;
use crate::testing::two_outputs;
use waysip_core::Selection;

fn selector(kind: SelectionType) -> Selector {
    let outputs = two_outputs();
    let screens = outputs.to_vec();
    Selector::new(Selection::new(kind, screens), outputs)
}

fn measure(_: usize, text: &str) -> (i32, i32) {
    (text.len() as i32 * 8, 12)
}

#[test]
fn positions_are_put_in_the_layout() {
    let s = selector(SelectionType::Area);
    assert_eq!(s.global(1, (10.0, 20.0)), Position { x: 1290.0, y: 20.0 });
    assert_eq!(s.global(9, (10.0, 20.0)), Position { x: 10.0, y: 20.0 });
}

#[test]
fn the_backdrop_alone_shows_before_an_area_starts() {
    let mut s = selector(SelectionType::Area);
    s.selection.pointer_moved(Position { x: 10.0, y: 10.0 });
    let views = s.frame(|i| i == 1, measure);
    assert_eq!(views.len(), 1, "only outputs shown");
    let OutputView::Frame {
        size,
        boxes,
        selection,
        label,
        ..
    } = &views[0].1
    else {
        panic!("{views:?}")
    };
    assert_eq!(*size, (640, 360));
    assert!(boxes.is_empty() && label.is_none());
    assert_eq!(*selection, [0.0; 4]);
}

#[test]
fn an_area_shows_on_every_output() {
    let mut s = selector(SelectionType::Area);
    s.selection.pointer_moved(Position { x: 10.0, y: 10.0 });
    s.selection.button_pressed(0);
    s.selection.pointer_moved(Position { x: 30.0, y: 30.0 });
    let views = s.frame(|_| true, measure);
    assert_eq!(views.len(), 2);
    assert!(
        views
            .iter()
            .all(|(_, v)| matches!(v, OutputView::Frame { .. }))
    );
}

#[test]
fn outputs_show_panels_on_those_shown_with_the_pointer_one_selected() {
    let mut s = selector(SelectionType::Screen);
    s.selection
        .pointer_entered(1, Position { x: 1300.0, y: 10.0 });
    let views = s.frame(|_| true, measure);
    let selected: Vec<_> = views
        .iter()
        .map(|(i, v)| match v {
            OutputView::Panel { selected, .. } => (*i, *selected),
            OutputView::Frame { .. } => panic!("{v:?}"),
        })
        .collect();
    assert_eq!(selected, [(0, false), (1, true)]);
    assert_eq!(s.frame(|i| i == 1, measure).len(), 1, "only outputs shown");
}

#[test]
fn dimensions_or_output_shows_panels_until_a_press() {
    let mut s = selector(SelectionType::DimensionsOrOutput);
    let views = s.frame(|_| true, measure);
    assert!(matches!(views[0].1, OutputView::Panel { .. }));
    s.selection.button_pressed(0);
    let views = s.frame(|_| true, measure);
    assert!(matches!(views[0].1, OutputView::Frame { .. }));
}

/// With two outputs every panel said the last output's name and description (each output
/// was drawn once per output, the last pass winning), so pointing at the first output
/// showed the second's name.
#[test]
fn each_panel_names_its_own_output() {
    let mut s = selector(SelectionType::Screen);
    s.selection
        .pointer_entered(0, Position { x: 10.0, y: 10.0 });
    let names: Vec<_> = s
        .frame(|_| true, measure)
        .into_iter()
        .map(|(i, v)| match v {
            OutputView::Panel {
                name, description, ..
            } => (i, name, description),
            OutputView::Frame { .. } => panic!("{v:?}"),
        })
        .collect();
    assert_eq!(
        names,
        [
            (0, "A".to_string(), "A monitor".to_string()),
            (1, "B".to_string(), "B monitor".to_string()),
        ]
    );
}

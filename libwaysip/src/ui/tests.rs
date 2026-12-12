use super::*;
use crate::testing::{FakePort, two_outputs};
use waysip_core::{Position, Selection, SelectionType, Style};

fn selector(kind: SelectionType) -> Selector {
    let outputs = two_outputs();
    let screens = outputs.iter().map(|o| o.screen.clone()).collect();
    Selector::new(Selection::new(kind, screens), outputs, Style::default())
}

const fn moved(x: f64, y: f64) -> Event {
    Event::Moved { x, y }
}

const fn button(pressed: bool, time: u32) -> Event {
    Event::Button { pressed, time }
}

const FRAME: Event = Event::Frame { time: 0 };

#[test]
fn a_drag_selects_an_area_in_layout_coordinates() {
    let mut port = FakePort::new([
        Event::Entered {
            output: 1,
            x: 10.0,
            y: 20.0,
        },
        button(true, 100),
        moved(110.0, 220.0),
        button(false, 116),
    ]);
    let mut s = selector(SelectionType::Area);
    run(&mut port, &mut s).unwrap();
    let info = s.area_info().unwrap();
    assert_eq!(info.left_top_point(), Position { x: 1290, y: 20 });
    assert_eq!((info.width(), info.height()), (100, 200));
    assert_eq!(info.screen_info.name, "B");
}

/// A drag across outputs keeps the pointer on the surface it began on until the release;
/// the enter on the other output comes in the same batch, and the selection ends there.
#[test]
fn the_rest_of_the_last_batch_is_handled() {
    let mut port = FakePort::batches([
        vec![moved(1000.0, 100.0)],
        vec![button(true, 0)],
        vec![moved(1500.0, 300.0)],
        vec![
            button(false, 16),
            Event::Entered {
                output: 1,
                x: 220.0,
                y: 300.0,
            },
        ],
        vec![moved(0.0, 0.0)],
    ]);
    let mut s = selector(SelectionType::Area);
    run(&mut port, &mut s).unwrap();
    let info = s.area_info().unwrap();
    assert_eq!(info.screen_info.name, "B");
    assert_eq!(info.left_top_point(), Position { x: 1000, y: 100 });
    assert_eq!(info.width(), 500, "not the next batch's move");
}

#[test]
fn escape_ends_with_nothing() {
    let mut port = FakePort::new([
        moved(10.0, 10.0),
        button(true, 0),
        Event::Key {
            code: 1,
            pressed: true,
        },
    ]);
    let mut s = selector(SelectionType::Area);
    run(&mut port, &mut s).unwrap();
    assert!(s.area_info().is_none());
}

/// However fast input comes, one frame is asked for until it comes, and it draws the
/// latest state.
#[test]
fn one_frame_at_a_time_drawing_the_latest_state() {
    let mut port = FakePort::new([
        moved(10.0, 10.0),
        button(true, 0),
        moved(20.0, 20.0),
        moved(30.0, 30.0),
        FRAME,
        moved(40.0, 40.0),
        button(false, 16),
    ]);
    let mut s = selector(SelectionType::Area);
    run(&mut port, &mut s).unwrap();
    assert_eq!(port.frames, 2, "one before the frame, one after");
    let draws = port.take_draws();
    assert_eq!(draws.len(), 2, "both outputs, once");
    let OutputView::Frame { selection, .. } = &draws[0].1 else {
        panic!()
    };
    assert_eq!(*selection, [10.0, 10.0, 30.0, 30.0]);
}

#[test]
fn moves_that_change_nothing_ask_for_no_frame() {
    let mut port = FakePort::new([moved(10.0, 10.0), moved(20.0, 20.0), button(true, 0)]);
    let mut s = selector(SelectionType::Point);
    run(&mut port, &mut s).unwrap();
    assert_eq!(port.frames, 1, "the press only");
    assert_eq!(
        s.area_info().unwrap().left_top_point(),
        Position { x: 20, y: 20 }
    );
}

#[test]
fn entering_sets_the_cursor_and_asks_for_a_frame() {
    let mut port = FakePort::new([
        Event::Entered {
            output: 0,
            x: 5.0,
            y: 5.0,
        },
        button(true, 0),
    ]);
    let mut s = selector(SelectionType::Point);
    run(&mut port, &mut s).unwrap();
    assert_eq!(port.cursors, [true]);
    assert_eq!(port.frames, 1);
}

/// While editing, the cursor is the crosshair over the rectangle and the default
/// elsewhere, judged before a move drags the rectangle along.
#[test]
fn editing_shows_the_crosshair_over_the_rectangle_only() {
    let mut port = FakePort::new([
        moved(0.0, 0.0),
        button(true, 0),
        moved(100.0, 100.0),
        button(false, 16),
        moved(300.0, 300.0),
        moved(50.0, 50.0),
        Event::Key {
            code: 28,
            pressed: true,
        },
    ]);
    let outputs = two_outputs();
    let screens = outputs.iter().map(|o| o.screen.clone()).collect();
    let selection = Selection::new(SelectionType::Area, screens).with_editing(true, None);
    let mut s = Selector::new(selection, outputs, Style::default());
    run(&mut port, &mut s).unwrap();
    assert_eq!(port.cursors, [true, true, false, true], "one a move");
    assert_eq!(s.area_info().unwrap().width(), 100);
}

#[test]
fn a_frame_on_output_mode_draws_the_panels() {
    let mut port = FakePort::new([
        Event::Entered {
            output: 0,
            x: 5.0,
            y: 5.0,
        },
        FRAME,
        button(true, 0),
    ]);
    let mut s = selector(SelectionType::Screen);
    run(&mut port, &mut s).unwrap();
    let draws = port.take_draws();
    assert_eq!(draws.len(), 2);
    assert!(matches!(
        draws[0].1,
        OutputView::Panel { selected: true, .. }
    ));
    assert_eq!(s.area_info().unwrap().screen_info.name, "A");
}

/// An output hot-plugged mid-selection is added to the selector and can be selected on.
#[test]
fn hot_plugged_output_joins_the_selection() {
    let extra = crate::testing::output("C", (1920, 0), (1280, 720), 1);
    let mut port = FakePort::new([
        Event::OutputAdded(Box::new(extra)),
        Event::Entered {
            output: 2,
            x: 100.0,
            y: 50.0,
        },
        button(true, 0),
        moved(250.0, 150.0),
        button(false, 16),
    ]);
    let mut s = selector(SelectionType::Area);
    run(&mut port, &mut s).unwrap();
    let info = s.area_info().unwrap();
    assert_eq!(info.screen_info.name, "C");
    assert_eq!(info.left_top_point(), Position { x: 2020, y: 50 });
    assert_eq!((info.width(), info.height()), (150, 100));
}

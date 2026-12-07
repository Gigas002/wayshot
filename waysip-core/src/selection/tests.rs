use super::*;

fn at(x: f64, y: f64) -> Position<f64> {
    Position { x, y }
}

fn screen(name: &str, x: i32, y: i32, width: i32, height: i32) -> ScreenInfo {
    ScreenInfo {
        position: Position { x, y },
        screen_size: Size { width, height },
        output_size: Size { width, height },
        name: name.to_string(),
        description: String::new(),
    }
}

/// Two outputs: 1280 x 720 at the origin, 640 x 360 to its right.
fn outputs() -> Vec<ScreenInfo> {
    vec![screen("A", 0, 0, 1280, 720), screen("B", 1280, 0, 640, 360)]
}

fn selection(kind: SelectionType) -> Selection {
    let mut s = Selection::new(kind, outputs());
    s.pointer_entered(0, at(0.0, 0.0));
    s
}

/// Press at `from`, move through `to`, release there; times 16 ms apart from `t`.
fn drag(s: &mut Selection, from: Position<f64>, to: Position<f64>, t: u32) {
    s.pointer_moved(from);
    s.button_pressed(t);
    s.pointer_moved(to);
    s.button_released(t + 16);
}

fn geometry(info: &AreaInfo) -> (i32, i32, i32, i32) {
    let p = info.left_top_point();
    (p.x, p.y, info.width(), info.height())
}

#[test]
fn the_default_mode_is_an_area() {
    assert_eq!(SelectionType::default(), SelectionType::Area);
}

#[test]
fn a_drag_selects_an_area_on_the_output_it_ends_on() {
    let mut s = selection(SelectionType::Area);
    drag(&mut s, at(100.0, 100.0), at(400.0, 300.0), 0);
    assert!(!s.running());
    let info = s.area_info().unwrap();
    assert_eq!(geometry(&info), (100, 100, 300, 200));
    assert_eq!(info.selected_screen_info().get_name(), "A");
    assert_eq!(info.effective_selection_type, None);
}

#[test]
fn a_drag_up_and_left_has_the_same_top_left_and_size() {
    let mut s = selection(SelectionType::Area);
    drag(&mut s, at(400.0, 300.0), at(100.0, 100.0), 0);
    let info = s.area_info().unwrap();
    assert_eq!(geometry(&info), (100, 100, 300, 200));
    assert_eq!(info.size(), Size::from((300, 200)));
    assert_eq!(info.size_f(), Size::from((300.0, 200.0)));
}

#[test]
fn an_area_shows_its_end_under_the_pointer_before_the_press() {
    let mut s = selection(SelectionType::Area);
    assert!(s.pointer_moved(at(50.0, 60.0)));
    assert_eq!(s.end(), Some(at(50.0, 60.0)));
    assert_eq!(s.start(), None);
    assert!(s.area_info().is_none());
}

#[test]
fn the_aspect_ratio_follows_the_longer_side_and_the_direction() {
    let mut s = selection(SelectionType::Area).with_aspect_ratio(Some((16.0, 9.0)));
    // Height-driven: 100 x 300 dragged becomes 533 x 300.
    drag(&mut s, at(100.0, 100.0), at(200.0, 400.0), 0);
    assert_eq!(geometry(&s.area_info().unwrap()), (100, 100, 533, 300));

    // Width-driven, up and left: 400 x 100 becomes 400 x 300 at 4:3.
    let mut s = selection(SelectionType::Area).with_aspect_ratio(Some((4.0, 3.0)));
    drag(&mut s, at(700.0, 600.0), at(300.0, 500.0), 0);
    assert_eq!(geometry(&s.area_info().unwrap()), (300, 300, 400, 300));
}

#[test]
fn the_release_keeps_the_aspect_ratio() {
    let mut s = selection(SelectionType::Area).with_aspect_ratio(Some((1.0, 1.0)));
    s.pointer_moved(at(0.0, 0.0));
    s.button_pressed(0);
    s.pointer_moved(at(100.0, 50.0));
    assert_eq!(s.end(), Some(at(100.0, 100.0)));
    s.button_released(16);
    assert_eq!(s.end(), Some(at(100.0, 100.0)));
}

#[test]
fn a_point_ends_at_the_press() {
    let mut s = selection(SelectionType::Point);
    assert!(!s.pointer_moved(at(640.0, 360.0)), "a point draws nothing");
    s.button_pressed(0);
    assert!(!s.running());
    assert_eq!(geometry(&s.area_info().unwrap()), (640, 360, 0, 0));
}

#[test]
fn an_output_ends_at_the_press_on_the_output_entered() {
    let mut s = Selection::new(SelectionType::Screen, outputs());
    s.pointer_entered(1, at(1500.0, 100.0));
    s.button_pressed(0);
    assert!(!s.running());
    assert_eq!(s.area_info().unwrap().screen_info.name, "B");
}

#[test]
fn dimensions_or_output_a_click_selects_the_output() {
    let mut s = Selection::new(SelectionType::DimensionsOrOutput, outputs());
    s.pointer_entered(1, at(1500.0, 100.0));
    s.button_pressed(1000);
    s.button_released(1016);
    let info = s.area_info().unwrap();
    assert_eq!(geometry(&info), (1280, 0, 640, 360));
    assert_eq!(info.effective_selection_type, Some(SelectionType::Screen));
}

#[test]
fn dimensions_or_output_a_slow_or_moving_press_is_a_drag() {
    // Held for 250 ms: a drag of nothing, not the output.
    let mut s = selection(SelectionType::DimensionsOrOutput);
    s.pointer_moved(at(200.0, 200.0));
    s.button_pressed(1000);
    s.button_released(1250);
    let info = s.area_info().unwrap();
    assert_eq!(geometry(&info), (200, 200, 0, 0));
    assert_eq!(info.effective_selection_type, Some(SelectionType::Area));

    // Moved 5 px: a drag.
    let mut s = selection(SelectionType::DimensionsOrOutput);
    drag(&mut s, at(200.0, 200.0), at(203.0, 204.0), 0);
    assert_eq!(geometry(&s.area_info().unwrap()), (200, 200, 3, 4));

    // A long drag.
    let mut s = selection(SelectionType::DimensionsOrOutput);
    drag(&mut s, at(100.0, 100.0), at(500.0, 400.0), 0);
    assert_eq!(geometry(&s.area_info().unwrap()), (100, 100, 400, 300));
}

#[test]
fn dimensions_or_output_times_wrap_around() {
    let mut s = selection(SelectionType::DimensionsOrOutput);
    s.pointer_moved(at(200.0, 200.0));
    s.button_pressed(u32::MAX - 5);
    s.button_released(10);
    assert_eq!(
        s.area_info().unwrap().effective_selection_type,
        Some(SelectionType::Screen)
    );
}

#[test]
fn a_release_without_a_press_seen_is_a_click() {
    let mut s = selection(SelectionType::DimensionsOrOutput);
    s.pointer_moved(at(200.0, 200.0));
    s.button_released(5000);
    assert_eq!(
        s.area_info().unwrap().effective_selection_type,
        Some(SelectionType::Screen)
    );
}

fn boxes() -> Vec<BoxInfo> {
    ["100,100 200x150", "500,300 300x200"]
        .map(|b| BoxInfo::get_box_from_str(b).unwrap())
        .to_vec()
}

#[test]
fn predefined_boxes_follow_the_pointer_and_a_click_picks_one() {
    let mut s = selection(SelectionType::PredefinedBoxes).with_boxes(boxes());
    assert!(s.pointer_moved(at(150.0, 150.0)));
    assert_eq!(s.start(), Some(at(100.0, 100.0)));
    assert!(s.pointer_moved(at(600.0, 350.0)));
    s.button_pressed(0);
    assert_eq!(s.start(), Some(at(500.0, 300.0)), "a press doesn't move it");
    s.button_released(16);
    assert!(!s.running());
    assert_eq!(geometry(&s.area_info().unwrap()), (500, 300, 300, 200));
}

#[test]
fn a_click_outside_every_box_selects_nothing() {
    let mut s = selection(SelectionType::PredefinedBoxes).with_boxes(boxes());
    s.pointer_moved(at(150.0, 150.0));
    s.pointer_moved(at(1000.0, 600.0));
    assert_eq!(s.end(), None);
    s.button_pressed(0);
    s.button_released(16);
    assert!(!s.running());
    assert!(s.area_info().is_none());
}

/// Run from a keybind with the pointer already on a window's box, a click without
/// moving canceled: only motion picked a box.
#[test]
fn entering_over_a_box_picks_it() {
    let mut s = Selection::new(SelectionType::PredefinedBoxes, outputs()).with_boxes(boxes());
    s.pointer_entered(0, at(150.0, 150.0));
    s.button_pressed(0);
    s.button_released(16);
    assert_eq!(geometry(&s.area_info().unwrap()), (100, 100, 200, 150));
}

#[test]
fn escape_cancels_and_forgets_the_selection() {
    let mut s = selection(SelectionType::Area);
    s.pointer_moved(at(100.0, 100.0));
    s.button_pressed(0);
    s.pointer_moved(at(300.0, 300.0));
    s.key(KEY_ESC, false);
    assert!(s.running(), "a release does nothing");
    s.key(KEY_ESC, true);
    assert!(!s.running());
    assert!(s.area_info().is_none());
}

#[test]
fn other_keys_do_nothing_unless_editing() {
    let mut s = selection(SelectionType::Area);
    s.key(DEFAULT_CONFIRM_KEY, true);
    s.key(30, true);
    assert!(s.running());
}

fn edited() -> Selection {
    let mut s = selection(SelectionType::Area).with_editing(true, None);
    drag(&mut s, at(0.0, 0.0), at(100.0, 100.0), 0);
    assert!(s.editing() && s.running());
    s
}

#[test]
fn editing_starts_after_the_drag_and_the_confirm_key_ends_it() {
    let mut s = edited();
    s.key(30, true);
    assert!(s.running());
    s.key(DEFAULT_CONFIRM_KEY, false);
    assert!(s.running());
    s.key(DEFAULT_CONFIRM_KEY, true);
    assert!(!s.running());
    assert_eq!(geometry(&s.area_info().unwrap()), (0, 0, 100, 100));
}

#[test]
fn the_confirm_key_can_be_another() {
    let mut s = selection(SelectionType::Area).with_editing(true, Some(57));
    drag(&mut s, at(0.0, 0.0), at(100.0, 100.0), 0);
    s.key(DEFAULT_CONFIRM_KEY, true);
    assert!(s.running());
    s.key(57, true);
    assert!(!s.running());
}

#[test]
fn editing_is_only_for_areas() {
    for kind in [SelectionType::Point, SelectionType::Screen] {
        let mut s = selection(kind).with_editing(true, None);
        s.button_pressed(0);
        s.button_released(16);
        assert!(!s.editing() && !s.running(), "{kind:?}");
    }
    // A click in DimensionsOrOutput is an output: no editing.
    let mut s = selection(SelectionType::DimensionsOrOutput).with_editing(true, None);
    s.button_pressed(0);
    s.button_released(16);
    assert!(!s.editing() && !s.running());
}

#[test]
fn the_handles_are_the_four_corners() {
    let s = edited();
    let corners = s.corners().unwrap();
    assert_eq!(corners[0], (Corner::Start, at(0.0, 0.0)));
    assert_eq!(corners[1], (Corner::End, at(100.0, 100.0)));
    assert_eq!(corners[2], (Corner::EndXStartY, at(100.0, 0.0)));
    assert_eq!(corners[3], (Corner::StartXEndY, at(0.0, 100.0)));
    assert!(selection(SelectionType::Area).corners().is_none());
}

#[test]
fn a_press_grabs_the_nearest_handle_in_reach_else_the_body() {
    let s = edited();
    assert_eq!(s.hit_test_handle(at(3.0, 4.0)), Some(Corner::Start));
    assert_eq!(s.hit_test_handle(at(97.0, 2.0)), Some(Corner::EndXStartY));
    assert_eq!(s.hit_test_handle(at(50.0, 50.0)), None);
    assert_eq!(s.hit_test(at(50.0, 50.0)), Some(DragTarget::Body));
    assert_eq!(
        s.hit_test(at(5.0, 5.0)),
        Some(DragTarget::Corner(Corner::Start)),
        "a corner wins over the body"
    );
    assert_eq!(s.hit_test(at(200.0, 200.0)), None);
    assert_eq!(selection(SelectionType::Area).hit_test(at(1.0, 1.0)), None);
}

#[test]
fn a_handle_drag_moves_its_corner_coordinates() {
    let cases = [
        (at(0.0, 0.0), at(5.0, 5.0), (5, 5, 95, 95)),
        (at(100.0, 100.0), at(150.0, 150.0), (0, 0, 150, 150)),
        (at(100.0, 0.0), at(30.0, 40.0), (0, 40, 30, 60)),
        (at(0.0, 100.0), at(30.0, 40.0), (30, 0, 70, 40)),
    ];
    for (grab, to, want) in cases {
        let mut s = edited();
        s.pointer_moved(grab);
        s.button_pressed(100);
        assert!(s.pointer_moved(to));
        s.button_released(116);
        assert!(s.editing(), "still editing");
        assert_eq!(geometry(&s.area_info().unwrap()), want, "{grab:?}");
    }
}

/// With `-a` and `-e`, dragging a corner handle used to ignore the aspect ratio.
#[test]
fn a_handle_drag_keeps_the_aspect_ratio() {
    // Start with a 200x100 (2:1) box at (100, 100)..(300, 200).
    let cases = [
        // Drag End right to (400, 220): dx=300, dy=120 -> 300x150 from (100, 100).
        (at(300.0, 200.0), at(400.0, 220.0), (100, 100, 300, 150)),
        // Drag Start up-left to (0, 80): anchor End (300, 200), dx=-300, dy=-120 -> 300x150 at (0, 50).
        (at(100.0, 100.0), at(0.0, 80.0), (0, 50, 300, 150)),
        // Drag EndXStartY to (400, 80): anchor StartXEndY (100, 200), dx=300, dy=-120 -> 300x150 at (100, 50).
        (at(300.0, 100.0), at(400.0, 80.0), (100, 50, 300, 150)),
        // Drag StartXEndY to (0, 220): anchor EndXStartY (300, 100), dx=-300, dy=120 -> 300x150 at (0, 100).
        (at(100.0, 200.0), at(0.0, 220.0), (0, 100, 300, 150)),
    ];
    for (grab, to, want) in cases {
        let mut s = selection(SelectionType::Area)
            .with_aspect_ratio(Some((2.0, 1.0)))
            .with_editing(true, None);
        drag(&mut s, at(100.0, 100.0), at(300.0, 200.0), 0);
        assert_eq!(geometry(&s.area_info().unwrap()), (100, 100, 200, 100));
        s.pointer_moved(grab);
        s.button_pressed(100);
        assert!(s.pointer_moved(to));
        s.button_released(116);
        assert_eq!(geometry(&s.area_info().unwrap()), want, "{grab:?}");
    }
}

#[test]
fn a_body_drag_moves_the_whole_rectangle() {
    let mut s = edited();
    s.pointer_moved(at(10.0, 10.0));
    s.button_pressed(100);
    s.pointer_moved(at(15.0, 25.0));
    s.button_released(116);
    assert_eq!(s.start(), Some(at(5.0, 15.0)));
    assert_eq!(s.end(), Some(at(105.0, 115.0)));
}

#[test]
fn moving_while_editing_without_a_grab_changes_nothing() {
    let mut s = edited();
    assert!(!s.pointer_moved(at(300.0, 300.0)));
    s.button_pressed(100);
    assert!(
        !s.pointer_moved(at(310.0, 310.0)),
        "a press outside grabs nothing"
    );
    assert_eq!(geometry(&s.area_info().unwrap()), (0, 0, 100, 100));
}

#[test]
fn the_crosshair_shows_except_while_editing_away_from_the_rectangle() {
    let mut s = selection(SelectionType::Area);
    assert!(s.wants_crosshair());
    let mut s2 = edited();
    s2.pointer_moved(at(50.0, 50.0));
    assert!(s2.wants_crosshair(), "over the body");
    s2.pointer_moved(at(300.0, 300.0));
    assert!(!s2.wants_crosshair());
    s.pointer_moved(at(300.0, 300.0));
    assert!(s.wants_crosshair());
}

#[test]
fn the_crosshair_at_a_point_uses_the_rectangle_before_the_move() {
    let mut s = edited();
    s.pointer_moved(at(300.0, 300.0));
    assert!(!s.wants_crosshair_at(at(300.0, 300.0)));
    assert!(s.wants_crosshair_at(at(50.0, 50.0)));
    // Dragging: the crosshair everywhere.
    s.pointer_moved(at(50.0, 50.0));
    s.button_pressed(100);
    assert!(s.wants_crosshair_at(at(300.0, 300.0)));
}

#[test]
fn the_effective_mode_falls_back_to_the_mode_asked_for() {
    let s = selection(SelectionType::Point);
    assert_eq!(s.kind(), SelectionType::Point);
    assert_eq!(s.effective_kind(), SelectionType::Point);
}

#[test]
fn entering_an_output_moves_the_selection_there() {
    let mut s = selection(SelectionType::Area);
    s.pointer_moved(at(1000.0, 100.0));
    s.button_pressed(0);
    assert!(s.pointer_entered(1, at(1500.0, 300.0)));
    s.pointer_moved(at(1500.0, 300.0));
    s.button_released(16);
    let info = s.area_info().unwrap();
    assert_eq!(s.output(), 1);
    assert_eq!(info.screen_info.name, "B");
    assert_eq!(geometry(&info), (1000, 100, 500, 200));
}

#[cfg(feature = "benchmark")]
#[test]
fn bench_records_frames_from_the_last_press_once_each() {
    let mut s = selection(SelectionType::Area).with_bench(true);
    s.frame_shown(1);
    s.button_pressed(0);
    s.frame_shown(10);
    s.frame_shown(10);
    s.frame_shown(26);
    s.pointer_moved(at(5.0, 5.0));
    s.button_released(30);
    assert_eq!(s.area_info().unwrap().timestamps_total, [10, 26]);
}

//! `WaySip` end to end on a private headless sway, driven by a virtual pointer and keyboard
//! (`waysip_wayland::testing`): what each mode returns, and that the overlay is gone
//! afterwards even when the caller keeps the connection.

use waysip_app::{AreaInfo, BoxInfo, SelectionType, WaySip};
use waysip_wayland::sway_or_skip;
use waysip_wayland::testing::{
    self, FRACTIONAL, Input, KEY_ENTER, KEY_ESC, ONE, Sway, SwayExt as _, TWO,
};

/// Builds and runs `waysip` on its own thread over a connection to `sway`, waits for the
/// overlay, lets `drive` act, and returns the result once the selection ends, after
/// checking the overlay is gone while the connection is still open.
fn select(
    sway: &Sway,
    layout: (u32, u32),
    waysip: impl FnOnce() -> WaySip + Send + 'static,
    drive: impl FnOnce(&mut Input),
) -> Option<AreaInfo> {
    let mut input = sway.input(layout);
    input.move_to(5, 5);
    let desktop = sway.screenshot();
    let conn = sway.connect();
    let kept = conn.clone();
    let selection = std::thread::spawn(move || waysip().with_connection(conn).get());
    sway.wait_for_change(&desktop);
    drive(&mut input);
    let info = selection.join().unwrap().expect("the selection ran");
    testing::wait_for("the overlay to go", || {
        (sway.screenshot() == desktop).then_some(())
    });
    drop(kept);
    info
}

fn geometry(info: &AreaInfo) -> (i32, i32, i32, i32) {
    let top_left = info.left_top_point();
    (top_left.x, top_left.y, info.width(), info.height())
}

#[test]
fn a_drag_selects_its_area_on_its_output() {
    let sway = sway_or_skip!(ONE);
    let info = select(&sway, (1280, 720), WaySip::new, |input| {
        input.drag((100, 100), (400, 300));
    })
    .expect("an area");
    assert_eq!(geometry(&info), (100, 100, 300, 200));
    let screen = info.selected_screen_info();
    assert_eq!(screen.name, "HEADLESS-1");
    assert_eq!(
        (screen.logical_size().width, screen.logical_size().height),
        (1280, 720)
    );
}

#[test]
fn escape_cancels_a_drag() {
    let sway = sway_or_skip!(ONE);
    let info = select(&sway, (1280, 720), WaySip::new, |input| {
        input.move_to(100, 100);
        input.down();
        input.move_to(300, 300);
        input.key(KEY_ESC);
    });
    assert!(info.is_none());
}

#[test]
fn output_mode_selects_the_output_clicked_in_logical_pixels() {
    let sway = sway_or_skip!(TWO);
    let waysip = move || WaySip::new().with_selection_type(SelectionType::Screen);
    let info = select(&sway, (1920, 720), waysip, |input| {
        input.move_to(1500, 100);
        input.click();
    })
    .expect("an output");
    let screen = info.selected_screen_info();
    assert_eq!(screen.name, "HEADLESS-2");
    assert_eq!(
        (screen.logical_position().x, screen.logical_position().y),
        (1280, 0)
    );
    assert_eq!(
        (screen.logical_size().width, screen.logical_size().height),
        (640, 360)
    );
}

#[test]
fn a_point_is_where_it_was_clicked() {
    let sway = sway_or_skip!(ONE);
    let waysip = move || WaySip::new().with_selection_type(SelectionType::Point);
    let info = select(&sway, (1280, 720), waysip, |input| {
        input.move_to(640, 360);
        input.click();
    })
    .expect("a point");
    assert_eq!(geometry(&info), (640, 360, 0, 0));
}

#[test]
fn a_click_picks_the_predefined_box_under_the_pointer() {
    let sway = sway_or_skip!(ONE);
    let boxes = ["100,100 200x150", "500,300 300x200"]
        .map(|b| BoxInfo::get_box_from_str(b).unwrap())
        .to_vec();
    let waysip = move || {
        WaySip::new()
            .with_selection_type(SelectionType::PredefinedBoxes)
            .with_predefined_boxes(boxes)
    };
    let info = select(&sway, (1280, 720), waysip, |input| {
        input.move_to(600, 350);
        input.click();
    })
    .expect("a box");
    assert_eq!(geometry(&info), (500, 300, 300, 200));
}

#[test]
fn an_edited_selection_ends_with_the_confirm_key() {
    let sway = sway_or_skip!(ONE);
    let waysip = move || WaySip::new().with_edit_selection();
    let info = select(&sway, (1280, 720), waysip, |input| {
        input.drag((100, 100), (400, 300));
        // The bottom-right handle, dragged further out.
        input.drag((400, 300), (500, 450));
        input.key(KEY_ENTER);
    })
    .expect("an area");
    assert_eq!(geometry(&info), (100, 100, 400, 350));
}

#[test]
fn a_drag_across_outputs_ends_on_the_output_it_ends_on() {
    let sway = sway_or_skip!(TWO);
    let info = select(&sway, (1920, 720), WaySip::new, |input| {
        input.drag((1000, 100), (1500, 300));
    })
    .expect("an area");
    assert_eq!(geometry(&info), (1000, 100, 500, 200));
    assert_eq!(info.selected_screen_info().name, "HEADLESS-2");
}

/// While dragging, the screen shows the backdrop around the selection, the desktop through
/// a clear selection, and the border on its edge.
#[test]
fn a_drag_shows_the_backdrop_the_border_and_the_desktop_inside() {
    let sway = sway_or_skip!(ONE);
    let blue = waysip_app::Color {
        r: 0.0,
        g: 0.0,
        b: 1.0,
        a: 1.0,
    };
    let red = waysip_app::Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let desktop = sway.screenshot();
    let info = select(
        &sway,
        (1280, 720),
        move || {
            WaySip::new()
                .with_background_color(blue)
                .with_border_text_color(red)
                .with_border_weight(4.0)
        },
        |input| {
            input.move_to(100, 100);
            input.down();
            input.move_to(300, 300);
            testing::wait_for("the first selection on screen", || {
                (sway.screenshot().pixel(300, 200) == [255, 0, 0]).then_some(())
            });
            // A frame once the opaque backdrop covers the surface: its callback went on
            // the hidden surface and never came, so the selection stopped following.
            input.move_to(500, 400);
            let shot = testing::wait_for("the selection on screen", || {
                let shot = sway.screenshot();
                (shot.pixel(500, 250) == [255, 0, 0]).then_some(shot)
            });
            assert_eq!(shot.pixel(50, 50), [0, 0, 255], "the backdrop");
            assert_eq!(shot.pixel(700, 600), [0, 0, 255], "the backdrop");
            assert_eq!(shot.pixel(100, 250), [255, 0, 0], "the left border");
            assert_eq!(shot.pixel(300, 400), [255, 0, 0], "the bottom border");
            assert_eq!(shot.pixel(300, 250), desktop.pixel(300, 250), "inside");
            input.up();
        },
    )
    .expect("an area");
    assert_eq!(geometry(&info), (100, 100, 400, 300));
}

/// At a fractional scale the selection is in logical pixels and shows where it is on the
/// output's pixels.
#[test]
fn a_drag_on_a_fractional_output_selects_and_shows_in_logical_pixels() {
    let sway = sway_or_skip!(FRACTIONAL);
    let red = waysip_app::Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let info = select(
        &sway,
        (1280, 720),
        move || {
            WaySip::new()
                .with_border_text_color(red)
                .with_border_weight(4.0)
        },
        |input| {
            input.move_to(100, 100);
            input.down();
            input.move_to(500, 400);
            // The left border at logical x = 100 is at x = 150 on the output.
            testing::wait_for("the border on screen", || {
                (sway.screenshot().pixel(150, 375) == [255, 0, 0]).then_some(())
            });
            input.up();
        },
    )
    .expect("an area");
    assert_eq!(geometry(&info), (100, 100, 400, 300));
}

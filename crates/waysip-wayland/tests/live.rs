//! The overlay on a private headless sway (the `testing` feature): its outputs, surfaces
//! that show what is drawn, input as events, and nothing left after closing.

use waysip_wayland::testing::{FRACTIONAL, Input, KEY_ESC, ONE, Sway, SwayExt as _, TWO};
use waysip_wayland::{Buffer, Event, Overlay, sway_or_skip};

/// A canvas that fills its buffer with one opaque colour.
struct Fill;

fn fill(rgb: u32) -> impl FnMut(usize, Buffer, (i32, i32), f64) -> Result<Fill, String> {
    move |_, mut buffer, _, _| {
        for px in buffer.as_mut().as_chunks_mut::<4>().0 {
            *px = (0xff00_0000 | rgb).to_ne_bytes();
        }
        Ok(Fill)
    }
}

/// Shows the overlay, and on another thread waits for it on screen and runs `drive`, while
/// this one takes events until `until` says stop. Returns them, and the overlay.
fn run(
    sway: &Sway,
    layout: (u32, u32),
    rgb: u32,
    drive: impl FnOnce(&mut Input) + Send,
    until: impl Fn(&Event) -> bool,
) -> (Vec<Event>, Overlay<Fill>) {
    let mut input = sway.input(layout);
    input.move_to(5, 5);
    let desktop = sway.screenshot();
    let mut overlay = Overlay::connect(Some(sway.connect())).unwrap();
    overlay.show(fill(rgb)).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            sway.wait_for_change(&desktop);
            drive(&mut input);
        });
        let mut events = Vec::new();
        loop {
            let event = overlay.next_event().unwrap();
            let stop = until(&event);
            events.push(event);
            if stop {
                break;
            }
        }
        (events, overlay)
    })
}

#[test]
fn the_outputs_are_read_with_their_place_and_scale() {
    let sway = sway_or_skip!(TWO);
    let overlay = Overlay::<Fill>::connect(Some(sway.connect())).unwrap();
    let outputs = overlay.outputs();
    let mut names: Vec<_> = outputs.iter().map(|o| o.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["HEADLESS-1", "HEADLESS-2"],
        "in the registry's order"
    );
    let second = outputs.iter().find(|o| o.name == "HEADLESS-2").unwrap();
    assert_eq!(second.scale, 2);
    assert_eq!(
        (second.logical_position().x, second.logical_position().y),
        (1280, 0)
    );
    let size = second.logical_size();
    assert_eq!((size.width, size.height), (640, 360));
    let mode = second.physical_size();
    assert_eq!((mode.width, mode.height), (1280, 720));
    assert_eq!(second.name, "HEADLESS-2");
    overlay.close();
}

#[test]
fn the_overlay_shows_its_buffers_and_takes_input_until_closed() {
    let sway = sway_or_skip!(ONE);
    let desktop = sway.screenshot();
    let (events, overlay) = run(
        &sway,
        (1280, 720),
        0x00ff00,
        |input| {
            input.move_to(100, 200);
            input.move_to(150, 250);
            input.click();
            input.key(KEY_ESC);
        },
        |event| matches!(event, Event::Key { pressed: false, .. }),
    );
    assert_eq!(
        sway.screenshot().pixel(640, 360),
        [0, 255, 0],
        "the canvas shows"
    );

    let entered = events.iter().find_map(|e| match e {
        Event::Entered { output, x, y } => Some((*output, *x, *y)),
        _ => None,
    });
    assert_eq!(entered, Some((0, 100.0, 200.0)), "the move onto it");
    assert!(
        events.contains(&Event::Moved { x: 150.0, y: 250.0 }),
        "{events:?}"
    );
    let buttons: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            Event::Button { pressed, time } => Some((*pressed, *time)),
            _ => None,
        })
        .collect();
    assert_eq!(buttons.len(), 2, "{events:?}");
    assert!(buttons[0].0 && !buttons[1].0);
    assert_eq!(buttons[1].1 - buttons[0].1, 16, "the compositor's times");
    let keys: Vec<_> = events
        .iter()
        .filter(|e| matches!(e, Event::Key { .. }))
        .collect();
    assert_eq!(
        keys,
        [
            &Event::Key {
                code: KEY_ESC,
                pressed: true
            },
            &Event::Key {
                code: KEY_ESC,
                pressed: false
            }
        ]
    );

    // Closing on a connection kept open still takes the overlay off the screen.
    let kept = overlay.connection().clone();
    overlay.close();
    waysip_wayland::testing::wait_for("the overlay to go", || {
        (sway.screenshot() == desktop).then_some(())
    });
    drop(kept);
}

#[test]
fn a_frame_comes_once_per_request_and_presents_draw() {
    let sway = sway_or_skip!(ONE);
    // A move once it shows, to take the first event after the configure.
    let (_, mut overlay) = run(
        &sway,
        (1280, 720),
        0x0000ff,
        |input| input.move_to(50, 50),
        |event| matches!(event, Event::Moved { .. } | Event::Entered { .. }),
    );
    assert!(overlay.is_inited(0));
    assert!(overlay.request_frame());
    assert!(!overlay.request_frame(), "one at a time");
    while !matches!(overlay.next_event().unwrap(), Event::Frame { .. }) {}
    assert!(overlay.request_frame(), "again after it came");
    overlay.present(0, [0, 0, 10, 10]);
    overlay.connection().flush().unwrap();
    assert_eq!(sway.screenshot().pixel(640, 360), [0, 0, 255]);
    overlay.close();
}

/// Dropping an `Overlay` without calling `close()` used to leave its surfaces on a
/// caller-kept connection.
#[test]
fn dropping_overlay_cleans_up_surfaces_on_kept_connection() {
    let sway = sway_or_skip!(ONE);
    let desktop = sway.screenshot();
    let kept = sway.connect();
    {
        let mut overlay = Overlay::connect(Some(kept.clone())).unwrap();
        overlay.show(fill(0xff0000)).unwrap();
        let mut input = sway.input((1280, 720));
        std::thread::scope(|scope| {
            scope.spawn(|| {
                sway.wait_for_change(&desktop);
                input.move_to(50, 50);
            });
            while !matches!(overlay.next_event().unwrap(), Event::Entered { .. }) {}
        });
        assert_eq!(sway.screenshot().pixel(640, 360), [255, 0, 0]);
        // Dropped here without `close()`.
    }
    waysip_wayland::testing::wait_for("the overlay to go on drop", || {
        (sway.screenshot() == desktop).then_some(())
    });
    drop(kept);
}

/// An output hot-plugged mid-selection used to get no overlay surface.
#[test]
fn hot_plugged_output_gets_an_overlay_surface() {
    let sway = sway_or_skip!(ONE);
    let desktop = sway.screenshot();
    let mut overlay = Overlay::connect(Some(sway.connect())).unwrap();
    overlay.show(fill(0x00aa55)).unwrap();
    let added = std::thread::scope(|scope| {
        scope.spawn(|| {
            sway.wait_for_change(&desktop);
            sway.swaymsg(&["create_output"]);
        });
        loop {
            if let Event::OutputAdded(info) = overlay.next_event().unwrap() {
                break info;
            }
        }
    });
    assert_eq!(added.name, "HEADLESS-2");
    assert_eq!(overlay.surfaces(), 2);
    // Pump until the new surface's configure attaches its buffer and paints green.
    let mut input = sway.input((2560, 720));
    std::thread::scope(|scope| {
        scope.spawn(|| {
            waysip_wayland::testing::wait_for("hot-plugged output to show overlay", || {
                let shot = sway.screenshot();
                (shot.width > 1280 && shot.pixel(shot.width - 10, 10) == [0, 0xaa, 0x55])
                    .then_some(())
            });
            input.key(KEY_ESC);
        });
        while !matches!(
            overlay.next_event().unwrap(),
            Event::Key { pressed: true, .. }
        ) {}
    });
    overlay.close();
}

/// An output unplugged mid-selection keeps its index (its surface closes): the other
/// output's surface still takes the pointer, under the same index.
#[test]
fn an_output_unplugged_mid_selection_keeps_the_indices() {
    let sway = sway_or_skip!(TWO);
    let desktop = sway.screenshot();
    let mut overlay = Overlay::connect(Some(sway.connect())).unwrap();
    overlay.show(fill(0x3366cc)).unwrap();
    assert_eq!(overlay.surfaces(), 2);
    let names: Vec<String> = overlay.outputs().iter().map(|o| o.name.clone()).collect();
    let first = names.iter().position(|n| n == "HEADLESS-1").unwrap();

    let mut input = sway.input((1280, 720));
    let entered = std::thread::scope(|scope| {
        scope.spawn(|| {
            sway.wait_for_change(&desktop);
            sway.swaymsg(&["output HEADLESS-2 unplug"]);
            input.move_to(100, 100);
        });
        // The pointer may enter where it already was as the surfaces map: wait for the
        // enter at the point it was moved to.
        loop {
            match overlay.next_event().unwrap() {
                Event::Entered { output, x, y }
                    if (x - 100.0).abs() < 1.0 && (y - 100.0).abs() < 1.0 =>
                {
                    break output;
                }
                Event::Moved { x, y } if (x - 100.0).abs() < 1.0 && (y - 100.0).abs() < 1.0 => {
                    break overlay.current();
                }
                _ => {}
            }
        }
    });
    assert_eq!(entered, first);
    assert_eq!(overlay.outputs().len(), 2, "indices stay put");
    overlay.close();
}

/// A scene is solid rectangles and images on subsurfaces over a clear surface; the canvas
/// shows again when presented, and input still goes to the surface under the parts.
#[test]
fn a_scene_shows_its_solids_and_images_then_the_canvas_again() {
    use waysip_core::{Color, Rect};
    use waysip_wayland::{Image, Scene, Solid};

    let sway = sway_or_skip!(ONE);
    let desktop = sway.screenshot();
    let (_, mut overlay) = run(
        &sway,
        (1280, 720),
        0x0000ff,
        |input| input.move_to(50, 50),
        |event| matches!(event, Event::Moved { .. } | Event::Entered { .. }),
    );
    let red = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    let image_pixels = vec![0xff00_ff00u32.to_ne_bytes(); 10 * 10].concat();
    let scene = Scene {
        solids: vec![Solid {
            rect: Rect {
                x: 100,
                y: 100,
                width: 200,
                height: 50,
            },
            color: red,
        }],
        images: vec![Image {
            at: (400, 300),
            size: (10, 10),
            pixels: (10, 10),
            data: &image_pixels,
        }],
    };
    overlay.present_scene(0, &scene).unwrap();
    overlay.connection().flush().unwrap();
    waysip_wayland::testing::wait_for("the scene", || {
        let shot = sway.screenshot();
        (shot.pixel(150, 120) == [255, 0, 0]).then_some(shot)
    });
    let shot = sway.screenshot();
    assert_eq!(shot.pixel(299, 149), [255, 0, 0], "the solid's far corner");
    assert_eq!(shot.pixel(405, 305), [0, 255, 0], "the image");
    assert_eq!(
        shot.pixel(640, 600),
        desktop.pixel(640, 600),
        "the desktop shows through the clear surface"
    );
    assert_eq!(
        shot.pixel(301, 151),
        desktop.pixel(301, 151),
        "past the solid"
    );

    overlay.present(0, [0, 0, 1280, 720]);
    overlay.connection().flush().unwrap();
    waysip_wayland::testing::wait_for("the canvas", || {
        (sway.screenshot().pixel(150, 120) == [0, 0, 255]).then_some(())
    });
    assert_eq!(
        sway.screenshot().pixel(405, 305),
        [0, 0, 255],
        "parts hidden"
    );
    overlay.close();
}

/// On an output at a fractional scale the canvas is made again at the scale the
/// compositor prefers, its buffer as many pixels as the output has, and shows.
#[test]
fn a_fractional_output_gets_a_buffer_of_its_pixels() {
    use std::sync::{Arc, Mutex};

    let sway = sway_or_skip!(FRACTIONAL);
    let mut input = sway.input((1280, 720));
    input.move_to(5, 5);
    let desktop = sway.screenshot();
    let made = Arc::new(Mutex::new(Vec::new()));
    let mut overlay = Overlay::connect(Some(sway.connect())).unwrap();
    let record = Arc::clone(&made);
    let mut paint = fill(0x00ff00);
    overlay
        .show(move |index, buffer, size, scale| {
            record.lock().unwrap().push((size, scale));
            paint(index, buffer, size, scale)
        })
        .unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            sway.wait_for_change(&desktop);
            input.move_to(50, 50);
        });
        while !matches!(
            overlay.next_event().unwrap(),
            Event::Moved { .. } | Event::Entered { .. }
        ) {}
    });
    let made = made.lock().unwrap().clone();
    assert_eq!(made.last(), Some(&((1920, 1080), 1.5)), "{made:?}");
    assert_eq!(sway.screenshot().pixel(1900, 1000), [0, 255, 0]);
    overlay.close();
}

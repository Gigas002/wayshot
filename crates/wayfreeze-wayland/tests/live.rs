//! Live tests of `wayfreeze-wayland` against a private headless sway
//! (`waycapture_wayland::testing`). Never touches the desktop session.

use waycapture_wayland::testing::{ONE, Sway, TWO};
use waycapture_wayland::{CapturedBuffer, Output, sway_or_skip};
use wayfreeze_wayland::freeze;

/// The color at the middle of `output`, as a fresh capture sees it.
fn middle(sway: &Sway, output: usize) -> Vec<u8> {
    let conn = sway.wayshot();
    let output = &conn.get_all_outputs()[output];
    let pixels = conn
        .screenshot_single_output(output, false)
        .expect("capture")
        .into_pixels()
        .expect("read the capture");
    let bpp = pixels.data.len() / (pixels.size.width * pixels.size.height) as usize;
    let at = ((pixels.size.height / 2 * pixels.size.width + pixels.size.width / 2) as usize) * bpp;
    pixels.data[at..at + 3].to_vec()
}

fn buffers(conn: &waycapture_wayland::WayshotConnection) -> Vec<(Output, CapturedBuffer)> {
    conn.get_all_outputs()
        .iter()
        .map(|output| {
            let buffer = conn
                .capture_output_buffer_shm(output, false)
                .expect("capture into a buffer");
            (output.clone(), buffer)
        })
        .collect()
}

#[test]
fn a_frozen_output_keeps_showing_its_capture_until_unfrozen() {
    let sway = sway_or_skip!(ONE);
    let before = middle(&sway, 0);
    assert_ne!(
        before,
        [0x80, 0x80, 0x80],
        "the background isn't the window's gray"
    );

    let conn = sway.wayshot();
    let frozen = freeze(&conn, &buffers(&conn)).expect("freeze");
    // The harness window is 0x808080 gray and tiled over the whole output.
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!(
        middle(&sway, 0),
        before,
        "the window is hidden while frozen"
    );

    frozen.unfreeze().expect("unfreeze");
    assert_eq!(
        middle(&sway, 0),
        [0x80, 0x80, 0x80],
        "the window shows once unfrozen"
    );
}

#[test]
fn every_output_is_frozen_and_dropping_unfreezes() {
    let sway = sway_or_skip!(TWO);
    let before = [middle(&sway, 0), middle(&sway, 1)];
    let conn = sway.wayshot();
    let frozen = freeze(&conn, &buffers(&conn)).expect("freeze");
    // Opens on the focused output, whichever it is.
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!([middle(&sway, 0), middle(&sway, 1)], before);
    drop(frozen);
    let after = [middle(&sway, 0), middle(&sway, 1)];
    assert!(
        after.contains(&vec![0x80, 0x80, 0x80]),
        "the window shows once the freeze is dropped: {after:?}"
    );
}

#[test]
fn dmabuf_captures_freeze_a_gpu_sway() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    let before = middle(&sway, 0);
    let mut conn = sway.wayshot();
    assert!(conn.use_compositor_dmabuf().expect("ask for the device"));
    let buffers: Vec<_> = conn
        .get_all_outputs()
        .iter()
        .map(|output| {
            let buffer = conn
                .capture_output_buffer_dmabuf(output, false)
                .expect("capture into a dmabuf");
            assert!(buffer.is_dmabuf());
            (output.clone(), buffer)
        })
        .collect();
    let frozen = freeze(&conn, &buffers).expect("freeze");
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!(
        middle(&sway, 0),
        before,
        "the window is hidden while frozen"
    );
    frozen.unfreeze().expect("unfreeze");
    assert_eq!(middle(&sway, 0), [0x80, 0x80, 0x80]);
}

//! End-to-end tests of the `wayfreeze` binary against a private headless sway
//! (`waycapture_wayland::testing`). Never touches the desktop session.

use std::io::{BufRead, BufReader};
use std::process::Stdio;

use waycapture_wayland::sway_or_skip;
use waycapture_wayland::testing::{self, ONE, Sway};

/// The color at the middle of the first output, as a fresh capture sees it.
fn middle(sway: &Sway) -> Vec<u8> {
    let conn = sway.wayshot();
    let pixels = conn
        .screenshot_single_output(&conn.get_all_outputs()[0], false)
        .expect("capture")
        .into_pixels()
        .expect("read the capture");
    let bpp = pixels.data.len() / (pixels.size.width * pixels.size.height) as usize;
    let at = ((pixels.size.height / 2 * pixels.size.width + pixels.size.width / 2) as usize) * bpp;
    pixels.data[at..at + 3].to_vec()
}

const GRAY: [u8; 3] = [0x80, 0x80, 0x80];

#[test]
fn a_command_runs_frozen_with_its_own_stdout_and_exit_code() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    let out = sway
        .command(env!("CARGO_BIN_EXE_wayfreeze"), &home)
        .args(["--", "sh", "-c", "echo child; exit 3"])
        .output()
        .expect("run wayfreeze");
    assert_eq!(
        out.status.code(),
        Some(3),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "child\n");
}

#[test]
fn without_a_command_it_prints_ready_and_holds_the_freeze_until_stdin_closes() {
    let sway = sway_or_skip!(ONE);
    holds_the_freeze_until_stdin_closes(&sway);
}

/// On a GPU sway the compositor names its device: the freeze is on dmabufs.
#[test]
fn a_gpu_sway_is_frozen_too() {
    let sway = waycapture_wayland::sway_gpu_or_skip!(ONE);
    holds_the_freeze_until_stdin_closes(&sway);
}

fn holds_the_freeze_until_stdin_closes(sway: &Sway) {
    let (_home, home) = testing::temp_home();
    let before = middle(sway);
    assert_ne!(before, GRAY);

    let mut child = sway
        .command(env!("CARGO_BIN_EXE_wayfreeze"), &home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("run wayfreeze");
    let mut ready = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut ready)
        .expect("read ready");
    assert_eq!(ready, "ready\n");

    // The harness window is 0x808080 gray and tiled over the whole output.
    let _window = sway.window("wayfreeze.test", "gray");
    assert_eq!(middle(sway), before, "the window is hidden while frozen");

    drop(child.stdin.take());
    let status = child.wait().expect("wait for wayfreeze");
    assert!(status.success());
    assert_eq!(middle(sway), GRAY, "the window shows once unfrozen");
}

#[test]
fn a_command_that_cannot_start_fails_with_exit_code_1_and_unfreezes() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    let _window = sway.window("wayfreeze.test", "gray");
    let out = sway
        .command(env!("CARGO_BIN_EXE_wayfreeze"), &home)
        .args(["--", "/nonexistent/wayfreeze-test"])
        .output()
        .expect("run wayfreeze");
    assert_eq!(out.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("/nonexistent/wayfreeze-test"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(middle(&sway), GRAY);
}

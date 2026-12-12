//! End-to-end tests of the `waypicker` binary against a private headless sway
//! (`waycapture_wayland::testing`). Never touches the desktop session.

use std::io::Write;
use std::process::Stdio;

use waycapture_wayland::sway_or_skip;
use waycapture_wayland::testing::{self, ONE};

#[test]
fn prints_the_color_of_a_window_from_the_argument_and_from_stdin() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    // The harness window is 0x808080 gray and tiled over the 1280x720 output. Its buffer is
    // Xrgb8888 with the X byte 0x80 too, which sway's capture passes on as alpha: only the
    // color channels are checked.
    let _window = sway.window("waypicker.test", "gray");

    let out = sway
        .command(env!("CARGO_BIN_EXE_waypicker"), &home)
        .args(["-f", "hex", "640,360"])
        .output()
        .expect("run waypicker");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "#808080\n");

    let mut child = sway
        .command(env!("CARGO_BIN_EXE_waypicker"), &home)
        .args(["--format", "rgb"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run waypicker");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"640,360 1x1\n")
        .unwrap();
    let out = child.wait_with_output().expect("wait for waypicker");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "rgb(128, 128, 128)\n");
}

#[test]
fn a_point_off_every_output_fails_with_exit_code_1() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    let out = sway
        .command(env!("CARGO_BIN_EXE_waypicker"), &home)
        .arg("5000,5000")
        .output()
        .expect("run waypicker");
    assert_eq!(out.status.code(), Some(1));
    // It said "no outputs supplied", naming neither the point nor what was wrong.
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "no output has the point (5000, 5000)\n"
    );
}

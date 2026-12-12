//! The waysip binary end to end on a private headless sway, driven by a virtual pointer and
//! keyboard (`waysip_wayland::testing`): what it prints and how it exits.

use std::process::{Output, Stdio};

use waysip_wayland::sway_or_skip;
use waysip_wayland::testing::{self, Input, KEY_ESC, ONE, Sway, SwayExt as _};

/// Runs waysip with `args` on `sway`, waits for its overlay, lets `drive` act, and returns
/// how it ended.
fn waysip(sway: &Sway, args: &[&str], drive: impl FnOnce(&mut Input)) -> Output {
    let (_home, home) = testing::temp_home();
    let mut input = sway.input((1280, 720));
    input.move_to(5, 5);
    let desktop = sway.screenshot();
    let child = sway
        .command(env!("CARGO_BIN_EXE_waysip"), &home)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    sway.wait_for_change(&desktop);
    drive(&mut input);
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn a_drag_prints_its_geometry() {
    let sway = sway_or_skip!(ONE);
    let out = waysip(&sway, &[], |input| input.drag((100, 100), (400, 300)));
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "100,100 300x200\n");
}

#[test]
fn escape_exits_1_and_prints_nothing() {
    let sway = sway_or_skip!(ONE);
    let out = waysip(&sway, &[], |input| {
        input.move_to(100, 100);
        input.key(KEY_ESC);
    });
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "Selection canceled\n");
}

#[test]
fn screen_info_describes_the_output_clicked() {
    let sway = sway_or_skip!(ONE);
    let out = waysip(&sway, &["-i"], |input| {
        input.move_to(100, 100);
        input.click();
    });
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        "Screen : HEADLESS-1 Headless output 1\nlogic_width: 1280, logic_height: 720\nwidth: 1280, height: 720\n"
    );
}

#[cfg(feature = "freeze")]
#[test]
fn freeze_captures_every_output_before_selecting() {
    let sway = sway_or_skip!(ONE);
    let out = waysip(&sway, &["--freeze"], |input| {
        input.drag((100, 100), (400, 300))
    });
    assert!(out.status.success(), "{}", text(&out.stderr));
    // A failed capture falls back to the live overlay with a warning.
    assert_eq!(text(&out.stderr), "");
    assert_eq!(text(&out.stdout), "100,100 300x200\n");
}

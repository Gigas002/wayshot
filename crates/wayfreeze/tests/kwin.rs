//! End-to-end tests of the `wayfreeze` binary built with `kwin` on a private headless KWin
//! (`waycapture_kwin::testing`): it has no ext-image-copy-capture, so wayfreeze freezes on
//! ScreenShot2's images. Never touches the desktop session. (A headless KWin's screen is
//! black, as its screenshot is: that the overlays show the uploaded image is checked on
//! sway, in wayfreeze-wayland's live tests.)
#![cfg(feature = "kwin")]

use std::io::{BufRead, BufReader};
use std::process::Stdio;

use waycapture_kwin::kwin_or_skip;

#[test]
fn a_command_runs_frozen_on_kwin() {
    let kwin = kwin_or_skip!();
    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayfreeze"))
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
fn it_holds_the_freeze_on_kwin_until_stdin_closes() {
    let kwin = kwin_or_skip!();
    let mut child = kwin
        .command(env!("CARGO_BIN_EXE_wayfreeze"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run wayfreeze");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .expect("read ready");
    assert_eq!(line, "ready\n");
    drop(child.stdin.take());
    let out = child.wait_with_output().expect("wait for wayfreeze");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

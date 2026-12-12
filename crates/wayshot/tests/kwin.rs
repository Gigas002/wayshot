//! End-to-end tests of the `wayshot` binary built with `kwin` on a private headless KWin
//! (`waycapture_kwin::testing`): it has no ext-image-copy-capture, so wayshot captures
//! through ScreenShot2. Never touches the desktop session.
#![cfg(feature = "kwin")]

use waycapture_kwin::kwin_or_skip;
use waycapture_kwin::testing::OUTPUT;

/// The width and height of a PNG file (its IHDR).
fn png_size(png: &[u8]) -> (u32, u32) {
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG file");
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

fn wayshot(kwin: &waycapture_kwin::testing::KWin, args: &[&str]) -> Vec<u8> {
    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayshot"))
        .args(args)
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    out.stdout
}

#[test]
fn outputs_are_listed_over_wayland_on_kwin() {
    let kwin = kwin_or_skip!();
    let out = wayshot(&kwin, &["--list-outputs"]);
    assert_eq!(String::from_utf8_lossy(&out).trim(), OUTPUT.0);
}

#[test]
fn an_output_an_area_and_everything_are_captured_through_kwin() {
    let kwin = kwin_or_skip!();
    let png = wayshot(&kwin, &["--encoding", "png", "-o", OUTPUT.0, "--stdout"]);
    assert_eq!(png_size(&png), (OUTPUT.1, OUTPUT.2));
    let png = wayshot(
        &kwin,
        &["--encoding", "png", "-G", "100,100 400x300", "--stdout"],
    );
    assert_eq!(png_size(&png), (400, 300));
    let png = wayshot(&kwin, &["--encoding", "png", "--stdout"]);
    assert_eq!(png_size(&png), (OUTPUT.1, OUTPUT.2));
}

#[test]
fn an_unknown_output_fails_on_kwin() {
    let kwin = kwin_or_skip!();
    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayshot"))
        .args(["-o", "NOPE-9", "--stdout"])
        .output()
        .expect("run wayshot");
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("NOPE-9"));
}

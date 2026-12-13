//! End-to-end tests of the `wayshot` binary built with `kwin` on a private headless KWin
//! (`waycapture_kwin::testing`): it has no ext-image-copy-capture, so wayshot captures
//! through ScreenShot2; built without `kwin`, it says what the compositor lacks. Never
//! touches the desktop session.

use waycapture_kwin::kwin_or_skip;
#[cfg(feature = "kwin")]
use waycapture_kwin::testing::OUTPUT;

/// The width and height of a PNG file (its IHDR).
#[cfg(feature = "kwin")]
fn png_size(png: &[u8]) -> (u32, u32) {
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "not a PNG file");
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

#[cfg(feature = "kwin")]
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

#[cfg(feature = "kwin")]
#[test]
fn outputs_are_listed_over_wayland_on_kwin() {
    let kwin = kwin_or_skip!();
    let out = wayshot(&kwin, &["--list-outputs"]);
    assert_eq!(String::from_utf8_lossy(&out).trim(), OUTPUT.0);
}

#[cfg(feature = "kwin")]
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

/// Regression: KWin padded a region partly off the outputs with transparent pixels and
/// captured one wholly off them as a transparent image; the Wayland path clips or fails.
#[cfg(feature = "kwin")]
#[test]
fn a_region_off_the_outputs_is_clipped_or_fails_on_kwin() {
    let kwin = kwin_or_skip!();
    let geometry = format!("{},{} 400x400", OUTPUT.1 - 80, OUTPUT.2 - 120);
    let png = wayshot(&kwin, &["--encoding", "png", "-G", &geometry, "--stdout"]);
    assert_eq!(png_size(&png), (80, 120));

    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayshot"))
        .args(["-G", "5000,5000 100x100", "--stdout"])
        .output()
        .expect("run wayshot");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty(), "no image");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("is on no output"),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[cfg(feature = "kwin")]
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

#[cfg(not(feature = "kwin"))]
#[test]
fn without_kwin_it_names_the_protocol_kde_lacks() {
    let kwin = kwin_or_skip!();
    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayshot"))
        .arg("--stdout")
        .output()
        .expect("run wayshot");
    assert_eq!(out.status.code(), Some(1));
    // It said "bind error: the requested global was not found in the registry".
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        "error: Cannot find required wayland protocol: ext_image_copy_capture_manager_v1\n"
    );
}

#[cfg(not(feature = "kwin"))]
#[test]
fn without_kwin_it_still_lists_the_outputs() {
    let kwin = kwin_or_skip!();
    let out = kwin
        .command(env!("CARGO_BIN_EXE_wayshot"))
        .arg("--list-outputs")
        .output()
        .expect("run wayshot");
    // It failed like a capture: "Cannot find required wayland protocol: ...".
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("{}\n", waycapture_kwin::testing::OUTPUT.0)
    );
}

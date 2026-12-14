//! End-to-end tests of the `wayshot` binary against private headless sway instances
//! (`waycapture_wayland::testing`). Never touches the desktop session or user config.

use waycapture_wayland::sway_or_skip;
use waycapture_wayland::testing::{self, ONE};

#[test]
fn list_outputs_and_json_and_info_print_headless_output() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .arg("--list-outputs")
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "HEADLESS-1");

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .arg("--list-outputs-json")
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let parsed: serde_json::Value = serde_json::from_slice(&out.stdout).expect("valid JSON output");
    assert_eq!(parsed.as_array().unwrap().len(), 1);
    assert_eq!(parsed[0]["name"], "HEADLESS-1");

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .arg("--list-outputs-info")
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("HEADLESS-1"));
}

#[test]
fn capture_output_region_and_unknown_targets() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["--encoding", "png", "-o", "HEADLESS-1", "--stdout"])
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stdout
            .starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'])
    );

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["--encoding", "png", "-G", "100,100 400x300", "--stdout"])
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stdout
            .starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'])
    );

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["-o", "definitely-not-a-real-output", "--stdout"])
        .output()
        .expect("run wayshot");
    assert!(!out.status.success());

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["--toplevel", "no-such-toplevel", "--stdout"])
        .output()
        .expect("run wayshot");
    assert!(!out.status.success());
}

#[cfg(feature = "notifications")]
#[test]
fn capturing_to_file_with_notifications_writes_png() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    let path = home.join("shot.png");

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["--encoding", "png"])
        .arg(&path)
        .output()
        .expect("run wayshot");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let bytes = std::fs::read(&path).expect("screenshot written");
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']));
}

/// Regression: a path naming an unset variable saved the screenshot into the current
/// directory, under a default name, and succeeded.
#[test]
fn a_path_naming_an_unset_variable_is_a_usage_error() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();
    let before = std::fs::read_dir(&home).unwrap().count();

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .current_dir(&home)
        .env_remove("WAYSHOT_UNSET_DIR")
        .args(["--encoding", "png", "$WAYSHOT_UNSET_DIR/shot.png"])
        .output()
        .expect("run wayshot");
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("'$WAYSHOT_UNSET_DIR/shot.png' names $WAYSHOT_UNSET_DIR, which is not set"),
        "{stderr}"
    );
    assert_eq!(
        std::fs::read_dir(&home).unwrap().count(),
        before,
        "no file saved"
    );
}

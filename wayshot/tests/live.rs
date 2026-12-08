//! End-to-end tests of the `wayshot` binary against private headless sway instances
//! (`libwayshot::testing`). Never touches the desktop session or user config.

#[cfg(feature = "clipboard")]
use std::process::Stdio;

use libwayshot::sway_or_skip;
use libwayshot::testing::{self, ONE};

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
        .args(["--encoding", "png", "-o", "HEADLESS-1", "-"])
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
        .args(["--encoding", "png", "-G", "100,100 400x300", "-"])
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
        .args(["-o", "definitely-not-a-real-output", "-"])
        .output()
        .expect("run wayshot");
    assert!(!out.status.success());

    let out = sway
        .command(env!("CARGO_BIN_EXE_wayshot"), &home)
        .args(["--toplevel", "no-such-toplevel", "-"])
        .output()
        .expect("run wayshot");
    assert!(!out.status.success());
}

#[cfg(feature = "notifications")]
#[test]
fn capturing_to_file_writes_png_and_notification_fork_does_not_hang() {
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

/// Regression test: the forked clipboard child used to inherit stdout/stderr and block
/// piped callers until overwritten.
#[cfg(feature = "clipboard")]
#[test]
fn clipboard_flag_does_not_hang_when_stdout_is_piped() {
    let sway = sway_or_skip!(ONE);
    let (_home, home) = testing::temp_home();

    let (tx, rx) = std::sync::mpsc::channel();
    let mut cmd = sway.command(env!("CARGO_BIN_EXE_wayshot"), &home);
    cmd.args(["--clipboard", "--encoding", "png", "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(feature = "notifications")]
    cmd.arg("--silent");

    std::thread::spawn(move || {
        let _ = tx.send(cmd.output());
    });

    match rx.recv_timeout(std::time::Duration::from_secs(15)) {
        Ok(result) => {
            let output = result.expect("run wayshot");
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(
                output
                    .stdout
                    .starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'])
            );
        }
        Err(_) => panic!("wayshot --clipboard with piped stdout hung for >15s"),
    }
}

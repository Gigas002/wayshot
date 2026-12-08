//! Offline integration tests for the `wayshot` binary: early exits, CLI errors, config
//! errors, and missing compositor handling. Each run uses an empty environment with a
//! temporary `HOME` and runtime directory (never touching user config or desktop session).

use std::process::{Command, Output, Stdio};

use libwayshot::testing;

fn wayshot(args: &[&str]) -> Output {
    let (_home, home) = testing::temp_home();
    let runtime = home.join("runtime");
    std::fs::create_dir(&runtime).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wayshot"));
    cmd.args(args)
        .env_clear()
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("XDG_RUNTIME_DIR", &runtime)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    cmd.output().expect("run wayshot binary")
}

#[test]
fn help_and_version_exit_0() {
    let out = wayshot(&["--help"]);
    assert!(out.status.success());
    assert!(!out.stdout.is_empty());

    let out = wayshot(&["--version"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("wayshot "));
}

#[cfg(feature = "completions")]
#[test]
fn completions_print_without_compositor() {
    let out = wayshot(&["--completions", "bash"]);
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("wayshot"));
}

#[test]
fn conflicting_flags_exit_nonzero_before_wayland() {
    let out = wayshot(&["--choose-output", "--toplevel", "x"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!out.stderr.is_empty());
}

#[test]
fn missing_config_and_no_compositor_fail_cleanly() {
    let out = wayshot(&["--config", "/nonexistent/wayshot/config.toml"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("config"), "{err}");
    assert!(!err.contains("panicked"), "{err}");

    let out = wayshot(&["--list-outputs"]);
    assert!(!out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.is_empty());
    assert!(!err.contains("panicked at"), "{err}");
}

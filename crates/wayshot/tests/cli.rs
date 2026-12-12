//! Offline integration tests for the `wayshot` binary: early exits, CLI errors, config
//! errors (exit code 2), `--no-config`, and missing compositor handling (exit code 1). Each
//! run uses an empty environment with a temporary `HOME` and runtime directory (never
//! touching user config or desktop session).

use std::path::Path;
use std::process::{Command, Output, Stdio};

use waycapture_wayland::testing;

fn wayshot_in(home: &Path, args: &[&str]) -> Output {
    let runtime = home.join("runtime");
    let _ = std::fs::create_dir_all(&runtime);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_wayshot"));
    cmd.args(args)
        .env_clear()
        .env("HOME", home)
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

fn wayshot(args: &[&str]) -> Output {
    let (_home, home) = testing::temp_home();
    wayshot_in(&home, args)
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
fn conflicting_flags_exit_2_before_wayland() {
    let out = wayshot(&["--choose-output", "--toplevel", "x"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(!out.stderr.is_empty());
}

#[test]
fn bad_usage_and_config_exit_2() {
    let out = wayshot(&["--config", "/nonexistent/wayshot/config.toml"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("config"), "{err}");
    assert!(!err.contains("panicked"), "{err}");

    let (_home, home) = testing::temp_home();
    let cfg_dir = home.join("config/wayshot");
    std::fs::create_dir_all(&cfg_dir).unwrap();
    let cfg_path = cfg_dir.join("config.toml");
    std::fs::write(&cfg_path, "[base]\nunknown_key = true\n").unwrap();

    let out = wayshot_in(&home, &["--list-outputs"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("unknown_key"), "{err}");

    // `--no-config` skips the broken default config file, so it reaches Wayland and exits 1.
    let out = wayshot_in(&home, &["--no-config", "--list-outputs"]);
    assert_eq!(out.status.code(), Some(1));

    // Invalid `-G` geometry exits 2 before connecting to Wayland.
    let out = wayshot(&["-G", "not-a-geometry", "--stdout"]);
    assert_eq!(out.status.code(), Some(2));

    // `-` is not stdout: the error names `--stdout`, before Wayland.
    let out = wayshot(&["-"]);
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("--stdout"), "{err}");

    // Invalid `--file-name-format` exits 2 before connecting to Wayland.
    let out = wayshot(&["--file-name-format", "shot-%K"]);
    assert_eq!(out.status.code(), Some(2));
}

/// Options that left wayshot (selection, freezing, the clipboard) exit 2, naming the option,
/// before Wayland.
#[test]
fn removed_options_exit_2() {
    for (flag, args) in [
        ("--no-freeze", &["--no-freeze"][..]),
        ("-g", &["-g"][..]),
        ("--geometry", &["--geometry"][..]),
        (
            "--geometry-foreground-color",
            &["--geometry-foreground-color", "#ffffffff"][..],
        ),
        (
            "--geometry-background-color",
            &["--geometry-background-color", "#00000050"][..],
        ),
        ("--color", &["--color"][..]),
        ("--clipboard", &["--clipboard"][..]),
    ] {
        let out = wayshot(args);
        assert_eq!(out.status.code(), Some(2), "{flag}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(flag), "{flag}: {err}");
    }

    for (key, config) in [
        ("freeze", "[base]\nfreeze = true\n"),
        ("clipboard", "[base]\nclipboard = true\n"),
        (
            "geometry_foreground_color",
            "[base]\ngeometry_foreground_color = \"#ffffffff\"\n",
        ),
        (
            "geometry_background_color",
            "[base]\ngeometry_background_color = \"#00000050\"\n",
        ),
        ("geometry", "[geometry]\nforeground_color = \"#ffffffff\"\n"),
    ] {
        let (_home, home) = testing::temp_home();
        let cfg_dir = home.join("config/wayshot");
        std::fs::create_dir_all(&cfg_dir).unwrap();
        std::fs::write(cfg_dir.join("config.toml"), config).unwrap();
        let out = wayshot_in(&home, &["--list-outputs"]);
        assert_eq!(out.status.code(), Some(2), "{key}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(key), "{key}: {err}");
    }
}

#[test]
fn missing_compositor_exits_1_cleanly() {
    let out = wayshot(&["--list-outputs"]);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.is_empty());
    assert!(!err.contains("panicked at"), "{err}");
}

//! The waysip binary without a compositor: exit codes and messages for bad usage, `-r`'s
//! stdin, completions, and a missing compositor. Each run has a temp `HOME` and runtime
//! directory and no `WAYLAND_DISPLAY`, so it can't reach a desktop.

use std::io::Write as _;
use std::process::{Command, Output, Stdio};

use waysip_wayland::testing;

/// Runs waysip with `args` and `stdin`.
fn waysip(args: &[&str], stdin: &[u8]) -> Output {
    let (_home, home) = testing::temp_home();
    let runtime = home.join("runtime");
    std::fs::create_dir(&runtime).unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_waysip"));
    cmd.args(args)
        .env_clear()
        .env("HOME", &home)
        .env("XDG_RUNTIME_DIR", &runtime)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        cmd.env("LLVM_PROFILE_FILE", profile);
    }
    let mut child = cmd.spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait_with_output().unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn bad_values_exit_2_with_a_message() {
    let cases: [(&[&str], &str); 6] = [
        (
            &["-b", "nothex"],
            "Err: Invalid color format `nothex`, expected `#rrggbbaa/rrggbbaa`\n",
        ),
        (
            &["-w", "wide"],
            "Invalid border weight, use -w <n> to set it\n",
        ),
        (
            &["-d", "-a", "not:a:ratio"],
            "Invalid aspect ratio format, use -a <width:height>\n",
        ),
        (&["-a", "bad:9"], "Invalid width in aspect ratio\n"),
        (&["-a", "16:bad"], "Invalid height in aspect ratio\n"),
        (
            &["-a", "0:9"],
            "Invalid aspect ratio, width and height must be positive numbers\n",
        ),
    ];
    for (args, message) in cases {
        let out = waysip(args, b"");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stderr), message);
        assert_eq!(text(&out.stdout), "");
    }
}

#[test]
fn unknown_and_conflicting_flags_exit_2() {
    for args in [&["--nope"][..], &["-p", "-d"]] {
        let out = waysip(args, b"");
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(
            text(&out.stderr).starts_with("error: "),
            "{}",
            text(&out.stderr)
        );
    }
}

#[test]
fn boxes_on_an_empty_stdin_exit_1() {
    let out = waysip(&["-r"], b"\n");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "Stdin is empty, please provide a list of boxes in the format `x,y WIDTHxHEIGHT`\n"
    );
}

#[test]
fn bad_boxes_exit_1_naming_the_line() {
    let out = waysip(&["-r"], b"10,20 30x40\n10,20\n");
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "Err: Invalid string format for Box `10,20`, expected `x,y WIDTHxHEIGHT`\n"
    );
}

/// Reading stdin panicked ("Failed to read stdin", exit 101) when it wasn't UTF-8.
#[test]
fn boxes_on_an_unreadable_stdin_exit_1() {
    let out = waysip(&["-r"], &[0xff, 0xfe, b'\n']);
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.starts_with("cannot read the boxes from stdin: "),
        "{err}"
    );
    assert!(!err.contains("panicked"), "{err}");
}

#[test]
fn without_a_compositor_it_exits_1_saying_so() {
    let out = waysip(&[], b"");
    assert_eq!(out.status.code(), Some(1));
    let err = text(&out.stderr);
    assert!(
        err.starts_with("Error: cannot connect to the compositor: "),
        "{err}"
    );
    assert_eq!(text(&out.stdout), "");
}

/// The flags that reach furthest before connecting fail as cleanly.
#[test]
fn every_mode_fails_cleanly_without_a_compositor() {
    let mut cases: Vec<&[&str]> =
        vec![&["-p"], &["-o"], &["-d", "-e", "--edit-selection-key", "5"]];
    if cfg!(feature = "benchmark") {
        cases.push(&["-p", "--bench"]);
    }
    if cfg!(feature = "freeze") {
        cases.push(&["-p", "--freeze"]);
    }
    for args in cases {
        let out = waysip(args, b"");
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        let err = text(&out.stderr);
        assert!(
            err.contains("Error: cannot connect to the compositor: "),
            "{args:?}: {err}"
        );
        assert!(!err.contains("panicked"), "{args:?}: {err}");
    }
}

#[test]
fn help_and_version_exit_0() {
    let out = waysip(&["--help"], b"");
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("-f <string>"));
    let out = waysip(&["--version"], b"");
    assert!(out.status.success());
    assert!(text(&out.stdout).starts_with("waysip "));
}

#[cfg(feature = "completions")]
#[test]
fn completions_print_a_script() {
    let out = waysip(&["--completions", "fish"], b"");
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("complete -c waysip"));
    assert_eq!(text(&out.stderr), "");
}

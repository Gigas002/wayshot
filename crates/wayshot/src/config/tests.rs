use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use clap::Parser;

use super::{FileConfig, default_path};
use crate::cli::Cli;
use crate::settings::Settings;

static COUNTER: AtomicU32 = AtomicU32::new(0);

fn temp_path(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "wayshot-config-test-{}-{}-{}.toml",
        std::process::id(),
        n,
        name
    ))
}

fn write_temp_toml(name: &str, contents: &str) -> PathBuf {
    let path = temp_path(name);
    let mut f = std::fs::File::create(&path).expect("create temp config file");
    f.write_all(contents.as_bytes())
        .expect("write temp config file");
    path
}

#[test]
fn default_file_config_is_all_none() {
    let config = FileConfig::default();
    assert!(config.base.is_none());
    assert!(config.file.is_none());
    assert!(config.encoding.is_none());
    assert!(config.notification.is_none());
}

#[test]
fn load_optional_returns_none_and_load_required_errors_for_missing_file() {
    let path = temp_path("does-not-exist");
    assert!(FileConfig::load_optional(&path).unwrap().is_none());
    let err = FileConfig::load_required(&path).unwrap_err().to_string();
    assert!(err.contains("not found"), "{err}");
}

#[test]
fn load_reports_invalid_toml_with_the_path() {
    let path = write_temp_toml("invalid", "this is not [ valid toml");
    let result = FileConfig::load_optional(&path);
    let _ = std::fs::remove_file(&path);
    let err = result.unwrap_err().to_string();
    assert!(err.contains(&path.display().to_string()), "{err}");
}

#[test]
fn load_rejects_unknown_keys_and_values() {
    for (toml, needle) in [
        ("[base]\ncursr = true\n", "cursr"),
        ("[bsae]\ncursor = true\n", "bsae"),
        ("[encoding.png]\nlevel = 1\n", "level"),
        ("[encoding.png]\ncompression = \"fastest\"\n", "fastest"),
        ("[encoding.png]\ncompression = 12\n", "12"),
        ("[encoding.png]\nfilter = \"paethh\"\n", "paethh"),
        ("[base]\nlog_level = \"verbose\"\n", "verbose"),
        ("[notification]\ntimeout = 5\n", "timeout"),
        // Regression: out-of-range/NaN JXL distance and effort were accepted at config load.
        ("[encoding.jxl]\ndistance = -1.0\n", "distance"),
        ("[encoding.jxl]\ndistance = 30.0\n", "distance"),
        ("[encoding.jxl]\ndistance = nan\n", "distance"),
        ("[encoding.jxl]\neffort = 0\n", "effort"),
        ("[encoding.jxl]\neffort = 11\n", "effort"),
    ] {
        let path = write_temp_toml("unknown", toml);
        let result = FileConfig::load_optional(&path);
        let _ = std::fs::remove_file(&path);
        let err = result.expect_err(toml).to_string();
        assert!(err.contains(needle), "{toml:?}: {err}");
    }
}

/// The example config shipped in `examples/config.toml` parses cleanly and resolves
/// to the exact same values as built-in `Settings::default()`.
#[test]
fn example_config_matches_settings_defaults() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/config.toml");
    let config = FileConfig::load_required(&path).expect("examples/config.toml must load");

    // Resolve with `--stdout` so the timestamped filename does not cause a second-boundary
    // flake.
    let from_example =
        Settings::resolve(&Cli::parse_from(["wayshot", "--stdout"]), &config).unwrap();
    let from_empty = Settings::resolve(
        &Cli::parse_from(["wayshot", "--stdout"]),
        &FileConfig::default(),
    )
    .unwrap();

    assert_eq!(from_example.cursor, from_empty.cursor);
    assert_eq!(from_example.delay, from_empty.delay);
    assert_eq!(from_example.encoding, from_empty.encoding);
    assert_eq!(from_example.stdout_print, from_empty.stdout_print);
    assert_eq!(from_example.jxl, from_empty.jxl);
    assert_eq!(from_example.png, from_empty.png);
    #[cfg(feature = "logger")]
    assert_eq!(from_example.log_level, from_empty.log_level);
    #[cfg(feature = "notifications")]
    {
        assert_eq!(from_example.notifications, from_empty.notifications);
        assert_eq!(from_example.notification, from_empty.notification);
    }

    // Check `[base] file = true` and `[file] name_format` match defaults too.
    let base = config.base.as_ref().expect("[base]");
    assert_eq!(base.file, Some(true));
    assert_eq!(base.stdout, Some(false));
    let file = config.file.as_ref().expect("[file]");
    assert_eq!(
        file.name_format.as_deref(),
        Some(crate::settings::DEFAULT_FILE_NAME_FORMAT)
    );
}

#[test]
fn load_parses_a_full_config_file() {
    let toml = r##"
[base]
output = "eDP-1"
cursor = true
delay = 100
file = true
stdout = false
log_level = "debug"
notifications = false

[file]
path = "/tmp"
name_format = "custom-%s"
encoding = "png"
"##;
    let path = write_temp_toml("full", toml);
    let config = FileConfig::load_required(&path);
    let _ = std::fs::remove_file(&path);
    let config = config.expect("valid config should parse");

    let base = config.base.expect("base section present");
    assert_eq!(base.output.as_deref(), Some("eDP-1"));
    assert_eq!(base.cursor, Some(true));
    assert_eq!(base.delay, Some(100));
    assert_eq!(base.notifications, Some(false));

    let file = config.file.expect("file section present");
    assert_eq!(file.name_format.as_deref(), Some("custom-%s"));
}

#[test]
fn load_parses_a_partial_config_file() {
    let toml = "[base]\ncursor = true\n";
    let path = write_temp_toml("partial", toml);
    let config = FileConfig::load_required(&path).expect("valid config should parse");
    let _ = std::fs::remove_file(&path);

    assert!(config.base.is_some());
    assert!(config.file.is_none());
    assert!(config.encoding.is_none());
    assert!(config.notification.is_none());
}

#[test]
fn default_path_ends_with_wayshot_config_toml_or_is_empty() {
    let path = default_path();
    let s = path.to_string_lossy();
    assert!(
        s.is_empty() || s.ends_with("wayshot/config.toml") || s.ends_with("wayshot\\config.toml")
    );
}

#[test]
fn removed_freeze_key_is_rejected_by_name() {
    let path = write_temp_toml("freeze", "[base]\nfreeze = true\n");
    let err = FileConfig::load_required(&path).unwrap_err();
    let _ = std::fs::remove_file(&path);
    assert!(err.to_string().contains("freeze"), "{err}");
}

#[test]
fn removed_notification_action_is_rejected_by_name() {
    let path = write_temp_toml("action", "[notification]\naction = \"xdg-open ~\"\n");
    let err = FileConfig::load_required(&path).unwrap_err();
    let _ = std::fs::remove_file(&path);
    assert!(err.to_string().contains("action"), "{err}");
}

#[test]
fn removed_selection_keys_are_rejected_by_name() {
    for (key, toml) in [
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
        let path = write_temp_toml(key, toml);
        let err = FileConfig::load_required(&path).unwrap_err();
        let _ = std::fs::remove_file(&path);
        assert!(err.to_string().contains(key), "{err}");
    }
}

#[test]
fn removed_clipboard_key_is_rejected_by_name() {
    let path = write_temp_toml("clipboard", "[base]\nclipboard = true\n");
    let err = FileConfig::load_required(&path).unwrap_err();
    let _ = std::fs::remove_file(&path);
    assert!(err.to_string().contains("clipboard"), "{err}");
}

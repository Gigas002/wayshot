use std::path::{Path, PathBuf};

use clap::Parser;
use image::codecs::png::{CompressionType, FilterType};

use super::{
    Command, Settings, get_absolute_path, get_default_file_name, get_expanded_path,
    get_full_file_name, resolve_jxl, resolve_png,
};
use crate::app::CaptureMode;
use crate::cli::Cli;
#[cfg(feature = "jxl")]
use crate::config::FileSection;
#[cfg(feature = "selector")]
use crate::config::GeometryConfig;
use crate::config::{BaseConfig, FileConfig, JxlConfig, PngCompression, PngConfig};
use crate::encoding::EncodingFormat;

fn cli(args: &[&str]) -> Cli {
    let mut full = vec!["wayshot"];
    full.extend_from_slice(args);
    Cli::parse_from(full)
}

fn config_with_base(base: BaseConfig) -> FileConfig {
    FileConfig {
        base: Some(base),
        ..FileConfig::default()
    }
}

// ─── cursor / freeze / delay precedence ────────────────────────────────────

#[test]
fn cursor_precedence() {
    assert!(
        !Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .cursor
    );
    let config = config_with_base(BaseConfig {
        cursor: Some(false),
        ..BaseConfig::default()
    });
    assert!(
        Settings::resolve(&cli(&["--cursor"]), &config)
            .unwrap()
            .cursor
    );

    let config = config_with_base(BaseConfig {
        cursor: Some(true),
        ..BaseConfig::default()
    });
    assert!(Settings::resolve(&cli(&[]), &config).unwrap().cursor);
}

#[test]
fn freeze_precedence() {
    assert!(
        Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .freeze
    );
    let config = config_with_base(BaseConfig {
        freeze: Some(true),
        ..BaseConfig::default()
    });
    assert!(
        !Settings::resolve(&cli(&["--no-freeze"]), &config)
            .unwrap()
            .freeze
    );

    let config = config_with_base(BaseConfig {
        freeze: Some(false),
        ..BaseConfig::default()
    });
    assert!(!Settings::resolve(&cli(&[]), &config).unwrap().freeze);
}

#[test]
fn delay_precedence() {
    assert_eq!(
        Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .delay,
        None
    );
    let config = config_with_base(BaseConfig {
        delay: Some(200),
        ..BaseConfig::default()
    });
    assert_eq!(
        Settings::resolve(&cli(&["--delay", "500"]), &config)
            .unwrap()
            .delay,
        Some(500)
    );
    assert_eq!(
        Settings::resolve(&cli(&[]), &config).unwrap().delay,
        Some(200)
    );
}

// ─── encoding precedence ───────────────────────────────────────────────────

#[test]
fn encoding_defaults_and_inference() {
    assert_eq!(
        Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .encoding,
        EncodingFormat::Png
    );

    #[cfg(feature = "jxl")]
    let (ext, expected) = ("jxl", EncodingFormat::Jxl);
    #[cfg(not(feature = "jxl"))]
    let (ext, expected) = ("png", EncodingFormat::Png);

    let settings =
        Settings::resolve(&cli(&[&format!("/tmp/shot.{ext}")]), &FileConfig::default()).unwrap();
    assert_eq!(settings.encoding, expected);
}

#[cfg(feature = "jxl")]
#[test]
fn encoding_flag_overrides_extension_and_config() {
    let config = FileConfig {
        file: Some(FileSection {
            encoding: Some(EncodingFormat::Png),
            ..FileSection::default()
        }),
        ..FileConfig::default()
    };
    let settings =
        Settings::resolve(&cli(&["--encoding", "jxl", "/tmp/shot.png"]), &config).unwrap();
    assert_eq!(settings.encoding, EncodingFormat::Jxl);
    assert!(settings.encoding_mismatch_warning.is_some());

    let config = FileConfig {
        file: Some(FileSection {
            encoding: Some(EncodingFormat::Jxl),
            ..FileSection::default()
        }),
        ..FileConfig::default()
    };
    assert_eq!(
        Settings::resolve(&cli(&[]), &config).unwrap().encoding,
        EncodingFormat::Jxl
    );
}

// ─── file / stdout resolution ──────────────────────────────────────────────

#[test]
fn file_and_stdout_resolution() {
    let settings = Settings::resolve(&cli(&["-"]), &FileConfig::default()).unwrap();
    assert!(settings.stdout_print);
    assert!(settings.file.is_none());

    let settings = Settings::resolve(&cli(&["/tmp"]), &FileConfig::default()).unwrap();
    assert!(settings.file.is_some());
    assert!(!settings.stdout_print);
    assert!(settings.file.unwrap().starts_with("/tmp"));

    let config = config_with_base(BaseConfig {
        file: Some(false),
        stdout: Some(false),
        ..BaseConfig::default()
    });
    let settings = Settings::resolve(&cli(&[]), &config).unwrap();
    assert!(settings.file.is_none());
    assert!(!settings.stdout_print);

    let config = config_with_base(BaseConfig {
        stdout: Some(true),
        ..BaseConfig::default()
    });
    assert!(Settings::resolve(&cli(&[]), &config).unwrap().stdout_print);
}

#[test]
fn partial_base_keeps_saving_files() {
    let config: FileConfig = toml::from_str("[base]\ncursor = true\n").unwrap();
    let settings = Settings::resolve(&cli(&[]), &config).unwrap();
    assert!(settings.cursor);
    assert!(settings.file.is_some(), "no file would be written");

    let config: FileConfig = toml::from_str("[base]\nfile = false\n").unwrap();
    assert!(
        Settings::resolve(&cli(&[]), &config)
            .unwrap()
            .file
            .is_none()
    );
}

// ─── command & capture mode resolution ─────────────────────────────────────

#[test]
fn query_commands_and_default_screenshot_all() {
    assert_eq!(
        Settings::resolve(&cli(&["--list-outputs"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::ListOutputs
    );
    assert_eq!(
        Settings::resolve(&cli(&["--list-outputs-json"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::ListOutputsJson
    );
    assert_eq!(
        Settings::resolve(&cli(&["--list-outputs-info"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::ListOutputsInfo
    );
    assert_eq!(
        Settings::resolve(&cli(&["--list-toplevels"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::ListToplevels
    );
    assert_eq!(
        Settings::resolve(&cli(&["--list-toplevels-json"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::ListToplevelsJson
    );
    assert_eq!(
        Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::All)
    );
}

#[cfg(feature = "color_picker")]
#[test]
fn color_flag_selects_color_picker_command() {
    let settings = Settings::resolve(&cli(&["--color"]), &FileConfig::default()).unwrap();
    assert!(matches!(settings.command, Command::ColorPicker(_)));
}

#[test]
fn capture_modes_resolve_correctly() {
    assert_eq!(
        Settings::resolve(&cli(&["--toplevel", "abc"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::Toplevel("abc".to_string()))
    );
    assert_eq!(
        Settings::resolve(&cli(&["--choose-toplevel"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::ChooseToplevel)
    );
    assert_eq!(
        Settings::resolve(&cli(&["-o", "eDP-1"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::Output("eDP-1".to_string()))
    );
    assert_eq!(
        Settings::resolve(&cli(&["--choose-output"]), &FileConfig::default())
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::ChooseOutput)
    );

    let config = config_with_base(BaseConfig {
        output: Some("HDMI-A-1".to_string()),
        ..BaseConfig::default()
    });
    assert_eq!(
        Settings::resolve(&cli(&[]), &config).unwrap().command,
        Command::Screenshot(CaptureMode::Output("HDMI-A-1".to_string()))
    );
    assert_eq!(
        Settings::resolve(&cli(&["-o", "eDP-1"]), &config)
            .unwrap()
            .command,
        Command::Screenshot(CaptureMode::Output("eDP-1".to_string()))
    );
}

#[test]
fn geometry_string_parses_and_rejects_invalid() {
    let settings =
        Settings::resolve(&cli(&["-G", "10,20 300x400"]), &FileConfig::default()).unwrap();
    match settings.command {
        Command::Screenshot(CaptureMode::GeometryRegion(region)) => {
            assert_eq!(region.inner.position.x, 10);
            assert_eq!(region.inner.position.y, 20);
            assert_eq!(region.inner.size.width, 300);
            assert_eq!(region.inner.size.height, 400);
        }
        other => panic!("expected GeometryRegion, got {other:?}"),
    }

    let settings =
        Settings::resolve(&cli(&["-G", "-1920,-10 300x400"]), &FileConfig::default()).unwrap();
    match settings.command {
        Command::Screenshot(CaptureMode::GeometryRegion(region)) => {
            assert_eq!(region.inner.position.x, -1920);
            assert_eq!(region.inner.position.y, -10);
        }
        other => panic!("expected GeometryRegion, got {other:?}"),
    }

    assert!(Settings::resolve(&cli(&["-G", "not-valid"]), &FileConfig::default()).is_err());
}

#[cfg(feature = "selector")]
#[test]
fn interactive_geometry_color_precedence_and_legacy_fallback() {
    let config = FileConfig {
        geometry: Some(GeometryConfig {
            foreground_color: Some("#111111ff".to_string()),
            background_color: Some("#222222ff".to_string()),
        }),
        ..FileConfig::default()
    };
    let settings = Settings::resolve(
        &cli(&[
            "-g",
            "--geometry-foreground-color",
            "#aaaaaaaa",
            "--geometry-background-color",
            "#bbbbbbbb",
        ]),
        &config,
    )
    .unwrap();
    assert_eq!(
        settings.command,
        Command::Screenshot(CaptureMode::Geometry {
            foreground_color: Some("#aaaaaaaa".to_string()),
            background_color: Some("#bbbbbbbb".to_string()),
        })
    );

    let settings = Settings::resolve(&cli(&["-g"]), &config).unwrap();
    assert_eq!(
        settings.command,
        Command::Screenshot(CaptureMode::Geometry {
            foreground_color: Some("#111111ff".to_string()),
            background_color: Some("#222222ff".to_string()),
        })
    );

    let legacy: FileConfig = toml::from_str(
        "[base]\ngeometry_foreground_color = \"#010101ff\"\n\
         geometry_background_color = \"#020202ff\"\n\
         [geometry]\nbackground_color = \"#030303ff\"\n",
    )
    .unwrap();
    assert_eq!(
        Settings::resolve(&cli(&["-g"]), &legacy).unwrap().command,
        Command::Screenshot(CaptureMode::Geometry {
            foreground_color: Some("#010101ff".to_string()),
            background_color: Some("#030303ff".to_string()),
        })
    );
}

#[cfg(not(feature = "selector"))]
#[test]
fn geometry_without_selector_feature_returns_usage_error() {
    assert!(Settings::resolve(&cli(&["-g"]), &FileConfig::default()).is_err());
}

// ─── clipboard / notifications / logger / encoder settings ─────────────────

#[cfg(feature = "clipboard")]
#[test]
fn clipboard_precedence() {
    assert!(
        !Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .clipboard
    );
    assert!(
        Settings::resolve(&cli(&["--clipboard"]), &FileConfig::default())
            .unwrap()
            .clipboard
    );
    let config = config_with_base(BaseConfig {
        clipboard: Some(true),
        ..BaseConfig::default()
    });
    assert!(Settings::resolve(&cli(&[]), &config).unwrap().clipboard);
}

#[cfg(feature = "notifications")]
#[test]
fn notifications_precedence() {
    assert!(
        Settings::resolve(&cli(&[]), &FileConfig::default())
            .unwrap()
            .notifications
    );
    assert!(
        !Settings::resolve(&cli(&["--silent"]), &FileConfig::default())
            .unwrap()
            .notifications
    );
    let config = config_with_base(BaseConfig {
        notifications: Some(false),
        ..BaseConfig::default()
    });
    assert!(!Settings::resolve(&cli(&[]), &config).unwrap().notifications);

    let config = config_with_base(BaseConfig {
        notifications: Some(true),
        ..BaseConfig::default()
    });
    assert!(
        !Settings::resolve(&cli(&["--silent"]), &config)
            .unwrap()
            .notifications
    );
}

#[cfg(feature = "logger")]
#[test]
fn log_level_resolution() {
    use tracing::Level;
    assert_eq!(super::parse_log_level(Some("trace")), Level::TRACE);
    assert_eq!(super::parse_log_level(Some("debug")), Level::DEBUG);
    assert_eq!(super::parse_log_level(Some("info")), Level::INFO);
    assert_eq!(super::parse_log_level(Some("warn")), Level::WARN);
    assert_eq!(super::parse_log_level(Some("error")), Level::ERROR);
    assert_eq!(super::parse_log_level(Some("unknown")), Level::INFO);
    assert_eq!(super::parse_log_level(None), Level::INFO);

    let config = config_with_base(BaseConfig {
        log_level: Some("warn".to_string()),
        ..BaseConfig::default()
    });
    assert_eq!(
        Settings::resolve(&cli(&[]), &config).unwrap().log_level,
        Level::WARN
    );
    assert_eq!(
        Settings::resolve(&cli(&["--log-level", "debug"]), &config)
            .unwrap()
            .log_level,
        Level::DEBUG
    );
}

#[test]
fn jxl_and_png_settings_resolution() {
    let jxl = resolve_jxl(Some(&JxlConfig {
        lossless: Some(true),
        distance: Some(2.5),
        effort: Some(9),
    }));
    assert!(jxl.lossless);
    assert_eq!(jxl.distance, 2.5);
    assert_eq!(jxl.effort, 9);

    assert_eq!(
        resolve_jxl(Some(&JxlConfig {
            effort: Some(0),
            ..JxlConfig::default()
        }))
        .effort,
        1
    );
    assert_eq!(
        resolve_jxl(Some(&JxlConfig {
            effort: Some(255),
            ..JxlConfig::default()
        }))
        .effort,
        10
    );

    assert_eq!(resolve_png(None).compression, CompressionType::Level(3));
    assert_eq!(resolve_png(None).filter, FilterType::Adaptive);
    for (name, expected) in [
        ("default", CompressionType::Default),
        ("best", CompressionType::Best),
        ("fast", CompressionType::Fast),
        ("none", CompressionType::Uncompressed),
        ("uncompressed", CompressionType::Uncompressed),
        ("other", CompressionType::Default),
    ] {
        let png = resolve_png(Some(&PngConfig {
            compression: Some(PngCompression::Named(name.to_string())),
            filter: None,
        }));
        assert_eq!(png.compression, expected);
    }
    assert_eq!(
        resolve_png(Some(&PngConfig {
            compression: Some(PngCompression::Level(5)),
            filter: None,
        }))
        .compression,
        CompressionType::Level(5)
    );
    assert_eq!(
        resolve_png(Some(&PngConfig {
            compression: Some(PngCompression::Level(200)),
            filter: None,
        }))
        .compression,
        CompressionType::Default
    );
    for (name, expected) in [
        ("none", FilterType::NoFilter),
        ("sub", FilterType::Sub),
        ("up", FilterType::Up),
        ("avg", FilterType::Avg),
        ("paeth", FilterType::Paeth),
        ("adaptive", FilterType::Adaptive),
        ("unknown", FilterType::Adaptive),
    ] {
        let png = resolve_png(Some(&PngConfig {
            compression: None,
            filter: Some(name.to_string()),
        }));
        assert_eq!(png.filter, expected);
    }
}

// ─── path & filename helpers ───────────────────────────────────────────────

#[test]
fn path_and_filename_helpers() {
    assert_eq!(
        get_absolute_path(Path::new("/tmp/foo")),
        PathBuf::from("/tmp/foo")
    );
    let rel = get_absolute_path(Path::new("foo.png"));
    assert!(rel.is_absolute() && rel.ends_with("foo.png"));

    assert_eq!(
        get_expanded_path(Path::new("/tmp/foo")),
        PathBuf::from("/tmp/foo")
    );
    let unresolved = get_expanded_path(Path::new("$WAYSHOT_TEST_DEFINITELY_UNSET_VAR_XYZ/foo"));
    assert_eq!(unresolved, std::env::current_dir().unwrap_or_default());

    assert_eq!(
        get_default_file_name("literal-name", EncodingFormat::Png).unwrap(),
        PathBuf::from("literal-name.png")
    );

    let formatted =
        get_default_file_name("wayshot-%Y_%m_%d-%H_%M_%S", EncodingFormat::Png).unwrap();
    let formatted_str = formatted.to_string_lossy();
    assert_eq!(
        formatted_str.len(),
        "wayshot-2026_11_18-10_00_00.png".len(),
        "{formatted_str}"
    );
    assert!(formatted_str.starts_with("wayshot-2") && !formatted_str.contains('%'));

    let err = get_default_file_name("shot-%K", EncodingFormat::Png)
        .unwrap_err()
        .to_string();
    assert!(err.contains("shot-%K"), "{err}");

    let dir = std::env::temp_dir();
    assert_eq!(
        get_full_file_name(&dir, "wayshot-test-literal", EncodingFormat::Png).unwrap(),
        dir.join("wayshot-test-literal.png")
    );
    assert_eq!(
        get_full_file_name(
            Path::new("/tmp/some-nonexistent-file.jpg"),
            "ignored-format",
            EncodingFormat::Png,
        )
        .unwrap(),
        PathBuf::from("/tmp/some-nonexistent-file.png")
    );
}

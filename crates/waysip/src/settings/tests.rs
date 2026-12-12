use super::*;
use clap::Parser;

fn resolve_args(args: &[&str]) -> Result<Settings, UsageError> {
    let cli = Cli::try_parse_from(std::iter::once("waysip").chain(args.iter().copied())).unwrap();
    resolve(&cli)
}

fn selection(args: &[&str]) -> Selection {
    match resolve_args(args).unwrap().command {
        Command::Select(selection) => *selection,
        #[cfg(feature = "completions")]
        Command::Completions(_) => panic!("{args:?}"),
    }
}

#[test]
fn the_mode_comes_from_the_flags() {
    assert_eq!(selection(&["-p"]).mode, Mode::Point);
    assert_eq!(selection(&["-d", "-o"]).mode, Mode::DimensionsOrOutput);
    assert_eq!(selection(&["-d"]).mode, Mode::Area);
    assert_eq!(selection(&["-o"]).mode, Mode::Screen);
    assert_eq!(selection(&["-i"]).mode, Mode::Screen);
    assert_eq!(selection(&["-r"]).mode, Mode::Boxes);
}

/// Bare `waysip` (and `waysip -a 16:9`, `waysip -e`, `waysip -f ...`) used to do nothing
/// and exit 0; it selects an area, like `-d` and slurp.
#[test]
fn an_area_by_default() {
    for args in [&[][..], &["-a", "16:9"], &["-e"], &["-f", "%x\n"]] {
        assert_eq!(selection(args).mode, Mode::Area, "{args:?}");
    }
}

#[test]
fn modes_map_to_waysip_app_types() {
    assert_eq!(Mode::Point.selection_type(), SelectionType::Point);
    assert_eq!(Mode::Area.selection_type(), SelectionType::Area);
    assert_eq!(Mode::Screen.selection_type(), SelectionType::Screen);
    assert_eq!(
        Mode::DimensionsOrOutput.selection_type(),
        SelectionType::DimensionsOrOutput
    );
    assert_eq!(Mode::Boxes.selection_type(), SelectionType::PredefinedBoxes);
}

#[test]
fn the_format_is_f_or_the_screen_info_of_i() {
    assert_eq!(selection(&[]).format, format::DEFAULT);
    assert_eq!(selection(&["-f", "custom"]).format, "custom");
    let screen = selection(&["-i", "-f", "custom"]).format;
    assert!(screen.starts_with("Screen : %o %d"));
    // Every other format ends its line; `-i` ran into the shell prompt.
    assert!(screen.ends_with('\n'));
}

/// `-c` (border and text) and `-s` (selection) used to set each other's colour:
/// `-c 00ff00ff` filled the selection green.
#[test]
fn border_and_selection_colours_go_to_their_fields() {
    let style = selection(&["-c", "00ff00ff", "-s", "0000ffff"]).style;
    let opaque = |r, g, b| Color { r, g, b, a: 1.0 };
    assert_eq!(style.border_text_color, opaque(0.0, 1.0, 0.0));
    assert_eq!(style.foreground_color, opaque(0.0, 0.0, 1.0));
}

#[test]
fn the_style_takes_every_flag_over_the_defaults() {
    let style = selection(&[
        "-b",
        "#ff0000ff",
        "-B",
        "#00000000",
        "-w",
        "2.5",
        "-S",
        "20",
        "-F",
        "Mono",
    ])
    .style;
    assert_eq!(style.background_color.r, 1.0);
    assert_eq!(style.box_color.a, 0.0);
    assert_eq!(style.border_weight, 2.5);
    assert_eq!(style.font_size, 20);
    assert_eq!(style.font_name, "Mono");
    assert_eq!(selection(&[]).style, Style::default());
}

#[test]
fn editing_and_its_key() {
    assert_eq!(selection(&[]).edit, None);
    assert_eq!(selection(&["-e"]).edit, Some(None));
    assert_eq!(
        selection(&["-e", "--edit-selection-key", "15"]).edit,
        Some(Some(15))
    );
}

#[test]
fn bad_values_are_usage_errors_with_waysips_messages() {
    let cases: [(&[&str], &str); 11] = [
        (
            &["-b", "nothex"],
            "Err: Invalid color format `nothex`, expected `#rrggbbaa/rrggbbaa`",
        ),
        (
            &["-w", "wide"],
            "Invalid border weight, use -w <n> to set it",
        ),
        (
            &["-w", "NaN"],
            "Invalid border weight, use -w <n> to set it",
        ),
        (
            &["-w", "inf"],
            "Invalid border weight, use -w <n> to set it",
        ),
        (
            &["-S", "0"],
            "Invalid font size, use -S <n> with a positive integer",
        ),
        (
            &["-S", "3000000"],
            "Invalid font size, use -S <n> with a positive integer",
        ),
        (
            &["-a", "16"],
            "Invalid aspect ratio format, use -a <width:height>",
        ),
        (&["-a", "x:9"], "Invalid width in aspect ratio"),
        (&["-a", "16:y"], "Invalid height in aspect ratio"),
        (
            &["-a", "0:9"],
            "Invalid aspect ratio, width and height must be positive numbers",
        ),
        (
            &["-a", "inf:9"],
            "Invalid aspect ratio, width and height must be positive numbers",
        ),
    ];
    for (args, message) in cases {
        assert_eq!(
            resolve_args(args).unwrap_err().to_string(),
            message,
            "{args:?}"
        );
    }
}

/// Negative `-w` passed via `--` or `=-1` used to be accepted.
#[test]
fn negative_border_weight_and_font_size_are_rejected() {
    assert_eq!(
        resolve_args(&["-w=-1"]).unwrap_err(),
        UsageError::BorderWeight
    );
    assert_eq!(resolve_args(&["-S=-5"]).unwrap_err(), UsageError::FontSize);
}

#[test]
fn colours_are_checked_before_the_aspect_ratio() {
    let err = resolve_args(&["-a", "0:0", "-B", "bad"]).unwrap_err();
    assert!(matches!(err, UsageError::Color(_)), "{err:?}");
}

#[test]
fn aspect_ratios() {
    assert_eq!(parse_aspect_ratio("16:9"), Ok((16.0, 9.0)));
    assert_eq!(parse_aspect_ratio("1:2:3"), Err(UsageError::AspectFormat));
}

#[cfg(feature = "completions")]
#[test]
fn completions_are_a_command_of_their_own() {
    let settings = resolve_args(&["--completions", "fish"]).unwrap();
    assert_eq!(settings.command, Command::Completions(Shell::Fish));
}

#[cfg(feature = "logger")]
#[test]
fn the_log_level_defaults_to_info() {
    assert_eq!(resolve_args(&[]).unwrap().log_level, tracing::Level::INFO);
    assert_eq!(
        resolve_args(&["--log-level", "debug"]).unwrap().log_level,
        tracing::Level::DEBUG
    );
}

#[test]
fn a_font_path_must_be_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let font = dir.path().join("label.ttf");
    std::fs::write(&font, b"not checked here").unwrap();
    let path = font.to_str().unwrap();
    assert_eq!(selection(&["-F", path]).style.font_name, path);
    let missing = dir.path().join("missing.ttf");
    let missing = missing.to_str().unwrap();
    assert_eq!(
        resolve_args(&["-F", missing]).unwrap_err(),
        UsageError::FontFile(missing.to_string())
    );
    assert_eq!(
        resolve_args(&["-F", dir.path().to_str().unwrap()]).unwrap_err(),
        UsageError::FontFile(dir.path().to_str().unwrap().to_string()),
        "a directory isn't a font file"
    );
}

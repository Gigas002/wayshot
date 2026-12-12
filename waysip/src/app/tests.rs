use super::*;
use clap::Parser;
use libwaysip::{BoxInfo, Position, ScreenInfo, Size};

use crate::cli::Cli;

fn settings(args: &[&str]) -> Settings {
    let cli = Cli::try_parse_from(std::iter::once("waysip").chain(args.iter().copied())).unwrap();
    crate::settings::resolve(&cli).unwrap()
}

/// Returns `result` and keeps what it was asked.
struct FakeCompositor {
    result: Option<AreaInfo>,
    asked: Vec<(String, bool)>,
}

impl FakeCompositor {
    fn selecting(result: Option<AreaInfo>) -> Self {
        Self {
            result,
            asked: Vec::new(),
        }
    }
}

impl Compositor for FakeCompositor {
    fn select(&mut self, sip: WaySip, freeze: bool) -> Result<Option<AreaInfo>, WaySipError> {
        self.asked.push((format!("{sip:?}"), freeze));
        Ok(self.result.clone())
    }
}

/// An area from (10, 20) to (110, 170) on DP-2, 1280 x 720 at (1920, 0).
fn area(effective: Option<SelectionType>) -> AreaInfo {
    AreaInfo {
        box_info: BoxInfo {
            start_x: 10.0,
            start_y: 20.0,
            end_x: 110.0,
            end_y: 170.0,
        },
        screen_info: ScreenInfo {
            position: Position { x: 1920, y: 0 },
            screen_size: Size {
                width: 1280,
                height: 720,
            },
            output_size: Size {
                width: 2560,
                height: 1440,
            },
            name: "DP-2".to_string(),
            description: "A monitor".to_string(),
        },
        effective_selection_type: effective,
        #[cfg(feature = "benchmark")]
        timestamps_total: Vec::new(),
    }
}

fn no_stdin() -> Stdin<&'static [u8]> {
    Stdin {
        reader: b"",
        terminal: true,
    }
}

fn run_with(
    args: &[&str],
    stdin: Stdin<&[u8]>,
    compositor: &mut FakeCompositor,
) -> (Result<(), AppError>, String) {
    let mut out = Vec::new();
    let result = run(
        &settings(args),
        stdin,
        compositor,
        &mut out,
        &mut Vec::new(),
    );
    (result, String::from_utf8(out).unwrap())
}

#[test]
fn a_selection_prints_in_the_format() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let (result, out) = run_with(&[], no_stdin(), &mut fake);
    result.unwrap();
    assert_eq!(out, "10,20 100x150\n");
    let (result, out) = run_with(&["-f", "%o %wx%h"], no_stdin(), &mut fake);
    result.unwrap();
    assert_eq!(out, "DP-2 100x150");
}

#[test]
fn outputs_print_the_output() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let (_, out) = run_with(&["-o"], no_stdin(), &mut fake);
    assert_eq!(out, "1920,0 1280x720\n");
    let (_, out) = run_with(&["-i"], no_stdin(), &mut fake);
    assert_eq!(
        out,
        "Screen : DP-2 A monitor\nlogic_width: 1280, logic_height: 720\nwidth: 2560, height: 1440\n"
    );
}

#[test]
fn dimensions_or_output_prints_what_the_click_or_drag_made_it() {
    let mut click = FakeCompositor::selecting(Some(area(Some(SelectionType::Screen))));
    let (_, out) = run_with(&["-d", "-o"], no_stdin(), &mut click);
    assert_eq!(out, "1920,0 1280x720\n");
    let mut drag = FakeCompositor::selecting(Some(area(Some(SelectionType::Area))));
    let (_, out) = run_with(&["-d", "-o"], no_stdin(), &mut drag);
    assert_eq!(out, "10,20 100x150\n");
}

/// Esc used to exit 0 with "Selection canceled", so `waysip && grim -g ...` went on with an
/// empty geometry. It is a failure now, like slurp.
#[test]
fn a_canceled_selection_fails_and_prints_nothing() {
    let mut fake = FakeCompositor::selecting(None);
    let (result, out) = run_with(&[], no_stdin(), &mut fake);
    let err = result.unwrap_err();
    assert!(matches!(err, AppError::Canceled));
    assert_eq!(err.to_string(), "Selection canceled");
    assert_eq!(out, "");
}

#[test]
fn the_request_carries_the_flags() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let _ = run_with(
        &["-p", "-c", "00ff00ff", "-w", "3", "-F", "Mono"],
        no_stdin(),
        &mut fake,
    );
    let (asked, freeze) = &fake.asked[0];
    assert!(!freeze);
    assert!(asked.contains("selection_type: Point"), "{asked}");
    assert!(
        asked.contains("border_text_color: Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 }"),
        "{asked}"
    );
    assert!(asked.contains("border_weight: 3.0"), "{asked}");
    assert!(asked.contains("font_name: \"Mono\""), "{asked}");
    let _ = run_with(
        &["-a", "4:3", "-e", "--edit-selection-key", "57"],
        no_stdin(),
        &mut fake,
    );
    let (asked, _) = &fake.asked[1];
    assert!(asked.contains("aspect_ratio: Some((4.0, 3.0))"), "{asked}");
    assert!(asked.contains("edit_selection: true"), "{asked}");
    assert!(asked.contains("confirm_key: Some(57)"), "{asked}");
}

#[test]
fn boxes_come_from_stdin() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let stdin = Stdin {
        reader: &b"10,20 100x150 a window\n\n"[..],
        terminal: false,
    };
    let (result, _) = run_with(&["-r"], stdin, &mut fake);
    result.unwrap();
    let (asked, _) = &fake.asked[0];
    assert!(asked.contains("selection_type: PredefinedBoxes"), "{asked}");
    assert!(asked.contains("end_y: 170.0"), "{asked}");
}

#[test]
fn boxes_need_a_pipe_with_boxes() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let piped = |text: &'static [u8]| Stdin {
        reader: text,
        terminal: false,
    };
    let cases = [
        (
            no_stdin(),
            "No piped stdin, please pipe a list of boxes to stdin",
        ),
        (
            piped(b" \n"),
            "Stdin is empty, please provide a list of boxes in the format `x,y WIDTHxHEIGHT`",
        ),
        (
            piped(b"10,20\n"),
            "Err: Invalid string format for Box `10,20`, expected `x,y WIDTHxHEIGHT`",
        ),
    ];
    for (stdin, message) in cases {
        let (result, _) = run_with(&["-r"], stdin, &mut fake);
        assert_eq!(result.unwrap_err().to_string(), message);
    }
    assert!(fake.asked.is_empty(), "no selection without boxes");
}

/// Reading stdin panicked ("Failed to read stdin") when it failed, as on invalid UTF-8.
#[test]
fn unreadable_stdin_is_an_error() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let stdin = Stdin {
        reader: &[0xff, 0xfe][..],
        terminal: false,
    };
    let (result, _) = run_with(&["-r"], stdin, &mut fake);
    let err = result.unwrap_err();
    assert!(matches!(err, AppError::ReadStdin(_)), "{err:?}");
    assert!(
        err.to_string()
            .starts_with("cannot read the boxes from stdin: ")
    );
}

/// stdout closed early (`waysip | head -c0`) isn't a failure.
#[test]
fn a_closed_stdout_is_not_an_error() {
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let result = run(
        &settings(&[]),
        no_stdin(),
        &mut fake,
        &mut Closed,
        &mut Vec::new(),
    );
    assert!(result.is_ok());
}

#[cfg(feature = "completions")]
#[test]
fn completions_print_without_selecting() {
    let mut fake = FakeCompositor::selecting(None);
    let (result, out) = run_with(&["--completions", "bash"], no_stdin(), &mut fake);
    result.unwrap();
    assert!(out.contains("waysip"));
    assert!(fake.asked.is_empty());
}

#[cfg(feature = "freeze")]
#[test]
fn freeze_is_passed_on() {
    let mut fake = FakeCompositor::selecting(Some(area(None)));
    let _ = run_with(&["--freeze"], no_stdin(), &mut fake);
    assert!(fake.asked[0].1);
}

#[cfg(feature = "benchmark")]
#[test]
fn bench_reports_to_the_diagnostics() {
    let mut info = area(None);
    info.timestamps_total = vec![0, 16, 32];
    let mut fake = FakeCompositor::selecting(Some(info));
    let mut out = Vec::new();
    let mut diag = Vec::new();
    run(
        &settings(&["-p", "--bench"]),
        no_stdin(),
        &mut fake,
        &mut out,
        &mut diag,
    )
    .unwrap();
    let diag = String::from_utf8(diag).unwrap();
    assert!(diag.contains("latencies     : [16, 16]"), "{diag}");
    assert_eq!(String::from_utf8(out).unwrap(), "10,20 100x150\n");
}

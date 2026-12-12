use std::io::Cursor;

use waypicker_app::{Color, ColorOutput, PixelSource, Position};

use super::{Stdin, run};
use crate::cli::Cli;
use crate::error::RunError;

/// A screen of one color, remembering where it was read.
#[derive(Default)]
struct FakeSource {
    read: Vec<Position>,
}

impl PixelSource for FakeSource {
    type Error = waypicker_app::Error;

    fn pixel(&mut self, point: Position) -> Result<Color, Self::Error> {
        self.read.push(point);
        Ok(Color::from([0xab, 0xcd, 0xef, 0xff]))
    }
}

fn cli(point: Option<&str>, format: ColorOutput) -> Cli {
    Cli {
        format,
        point: point.map(str::to_string),
    }
}

fn stdin(text: &str, terminal: bool) -> Stdin<Cursor<Vec<u8>>> {
    Stdin {
        terminal,
        reader: Cursor::new(text.as_bytes().to_vec()),
    }
}

/// Runs against a fake screen; what was printed and where the screen was read.
fn run_fake(
    cli: &Cli,
    stdin: Stdin<Cursor<Vec<u8>>>,
) -> (Result<(), RunError>, String, Vec<Position>) {
    let mut source = Some(FakeSource::default());
    let mut read = Vec::new();
    let mut out = Vec::new();
    let result = run(
        cli,
        stdin,
        || Ok(RecordingSource(source.take().unwrap(), &mut read)),
        &mut out,
    );
    (result, String::from_utf8(out).unwrap(), read)
}

/// Hands the points read back to the test after `run` drops the source.
struct RecordingSource<'a>(FakeSource, &'a mut Vec<Position>);

impl PixelSource for RecordingSource<'_> {
    type Error = waypicker_app::Error;

    fn pixel(&mut self, point: Position) -> Result<Color, Self::Error> {
        self.1.push(point);
        self.0.pixel(point)
    }
}

#[test]
fn the_argument_is_the_point() {
    let (result, out, read) = run_fake(&cli(Some("3,4"), ColorOutput::Hex), stdin("9,9", false));
    result.unwrap();
    assert_eq!(out, "#abcdef\n");
    assert_eq!(read, vec![Position { x: 3, y: 4 }]);
}

#[test]
fn without_an_argument_the_point_comes_from_stdin() {
    let (result, out, read) = run_fake(&cli(None, ColorOutput::Rgb), stdin("10,20 1x1\n", false));
    result.unwrap();
    assert_eq!(out, "rgb(171, 205, 239)\n");
    assert_eq!(read, vec![Position { x: 10, y: 20 }]);
}

#[test]
fn no_point_on_a_terminal_is_a_usage_error_before_connecting() {
    let mut out = Vec::new();
    let err = run(
        &cli(None, ColorOutput::Hex),
        stdin("", true),
        || -> Result<FakeSource, waypicker_app::Error> { panic!("connected") },
        &mut out,
    )
    .unwrap_err();
    assert_eq!(err.exit_code(), 2);
    assert!(err.to_string().contains("no point"), "{err}");
}

#[test]
fn a_bad_point_is_a_usage_error_naming_it_before_connecting() {
    let mut out = Vec::new();
    let err = run(
        &cli(Some("10;20"), ColorOutput::Hex),
        stdin("", false),
        || -> Result<FakeSource, waypicker_app::Error> { panic!("connected") },
        &mut out,
    )
    .unwrap_err();
    assert_eq!(err.exit_code(), 2);
    assert!(err.to_string().contains("10;20"), "{err}");
    assert!(out.is_empty());
}

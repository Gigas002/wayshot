use std::io::{self, Write};

use image::{DynamicImage, Rgba, RgbaImage};
use waycapture_core::{LogicalRegion, OutputInfo, Position, Region, Size};
use wayshot_core::EncodingFormat;

use super::{Request, screenshot, write_screenshot};
use crate::Error;
use wayshot_core::{Backend, Target, Toplevel};

/// Captures a 2x2 opaque image, remembering what it was asked for.
#[derive(Default)]
struct FakeBackend {
    asked: Vec<(Target, bool)>,
    missing: bool,
}

impl Backend for FakeBackend {
    type Error = Error;

    fn outputs(&self) -> Vec<OutputInfo> {
        Vec::new()
    }

    fn toplevels(&self) -> Vec<Toplevel> {
        Vec::new()
    }

    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error> {
        self.asked.push((target.clone(), cursor));
        if self.missing {
            return Err(Error::NotFound("No output named 'NOPE' found".to_string()));
        }
        Ok(DynamicImage::ImageRgba8(RgbaImage::from_pixel(
            2,
            2,
            Rgba([10, 20, 30, 255]),
        )))
    }
}

fn request(target: Target) -> Request {
    Request {
        target,
        cursor: true,
        encoding: EncodingFormat::Png,
        png: Default::default(),
        jxl: Default::default(),
    }
}

const PNG_MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];

#[test]
fn a_request_is_captured_as_asked_and_encoded() {
    let mut backend = FakeBackend::default();
    let region = LogicalRegion {
        inner: Region {
            position: Position { x: 1, y: 2 },
            size: Size {
                width: 3,
                height: 4,
            },
        },
    };
    let bytes = screenshot(&mut backend, &request(Target::Region(region))).unwrap();
    assert!(bytes.starts_with(&PNG_MAGIC));
    assert_eq!(backend.asked, vec![(Target::Region(region), true)]);
    let decoded = image::load_from_memory(&bytes).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (2, 2));
}

#[test]
fn a_capture_failure_is_returned_and_nothing_written() {
    let mut backend = FakeBackend {
        missing: true,
        ..Default::default()
    };
    let mut out = Vec::new();
    let err = write_screenshot(
        &mut backend,
        &request(Target::Output("NOPE".to_string())),
        &mut out,
    )
    .unwrap_err();
    assert!(matches!(err, Error::NotFound(_)), "{err}");
    assert!(out.is_empty());
}

#[test]
fn the_encoded_bytes_are_written() {
    let mut out = Vec::new();
    write_screenshot(&mut FakeBackend::default(), &request(Target::All), &mut out).unwrap();
    assert!(out.starts_with(&PNG_MAGIC));
}

struct BrokenPipe;

impl Write for BrokenPipe {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_write_failure_keeps_its_io_error() {
    let err = write_screenshot(
        &mut FakeBackend::default(),
        &request(Target::All),
        &mut BrokenPipe,
    )
    .unwrap_err();
    assert!(
        matches!(&err, Error::Write(e) if e.kind() == io::ErrorKind::BrokenPipe),
        "{err}"
    );
}

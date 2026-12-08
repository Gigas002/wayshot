use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::{DynamicImage, Rgba, RgbaImage};

use super::{Backend, CaptureMode, ShotResult, run};
#[cfg(feature = "color_picker")]
use crate::cli::ColorFormat;
#[cfg(feature = "notifications")]
use crate::config::NotificationConfig;
use crate::encoding::EncodingFormat;
use crate::error::AppError;
use crate::listing::{DisplayInfo, PositionInfo, SizeInfo, ToplevelInfo};
#[cfg(feature = "notifications")]
use crate::notification::Delivery;
use crate::settings::{Command, Settings};

struct FakeBackend {
    outputs: Vec<DisplayInfo>,
    toplevels: Vec<ToplevelInfo>,
    capture_err: Option<String>,
    written_files: Vec<(PathBuf, Vec<u8>)>,
    slept: Vec<Duration>,
    #[cfg(feature = "clipboard")]
    clipboard_copies: Vec<(EncodingFormat, usize)>,
    #[cfg(feature = "notifications")]
    success_notified: bool,
    #[cfg(feature = "notifications")]
    failure_notified: bool,
}

impl FakeBackend {
    fn new() -> Self {
        Self {
            outputs: vec![DisplayInfo {
                name: "DP-1".to_string(),
                description: "Primary".to_string(),
                size: SizeInfo {
                    width: 1920,
                    height: 1080,
                },
                logical_size: SizeInfo {
                    width: 1920,
                    height: 1080,
                },
                position: PositionInfo { x: 0, y: 0 },
            }],
            toplevels: vec![ToplevelInfo {
                title: "Shell".to_string(),
                app_id: "foot".to_string(),
                identifier: "tl-1".to_string(),
            }],
            capture_err: None,
            written_files: Vec::new(),
            slept: Vec::new(),
            #[cfg(feature = "clipboard")]
            clipboard_copies: Vec::new(),
            #[cfg(feature = "notifications")]
            success_notified: false,
            #[cfg(feature = "notifications")]
            failure_notified: false,
        }
    }
}

impl Backend for FakeBackend {
    fn outputs(&self) -> Vec<DisplayInfo> {
        self.outputs.clone()
    }

    fn toplevels(&self) -> Vec<ToplevelInfo> {
        self.toplevels.clone()
    }

    fn capture(
        &mut self,
        _mode: &CaptureMode,
        _cursor: bool,
        _freeze: bool,
    ) -> Result<(DynamicImage, ShotResult), AppError> {
        if let Some(msg) = &self.capture_err {
            return Err(AppError::NotFound(msg.clone()));
        }
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 255])));
        Ok((img, ShotResult::All))
    }

    #[cfg(feature = "color_picker")]
    fn pick_pixel(&mut self, _freeze: bool) -> Result<[u8; 4], AppError> {
        Ok([10, 20, 30, 255])
    }

    fn write_file(&mut self, path: &Path, bytes: &[u8]) -> Result<(), AppError> {
        self.written_files
            .push((path.to_path_buf(), bytes.to_vec()));
        Ok(())
    }

    #[cfg(feature = "clipboard")]
    fn copy_to_clipboard(
        &mut self,
        bytes: Vec<u8>,
        encoding: EncodingFormat,
    ) -> Result<(), AppError> {
        self.clipboard_copies.push((encoding, bytes.len()));
        Ok(())
    }

    #[cfg(feature = "notifications")]
    fn notify_success(
        &mut self,
        _result: &ShotResult,
        _delivery: Delivery<'_>,
        _config: &NotificationConfig,
    ) {
        self.success_notified = true;
    }

    #[cfg(feature = "notifications")]
    fn notify_failure(&mut self, _error: &AppError, _config: &NotificationConfig) {
        self.failure_notified = true;
    }

    fn sleep(&mut self, duration: Duration) {
        self.slept.push(duration);
    }
}

struct BrokenPipeWriter;

impl Write for BrokenPipeWriter {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "pipe closed"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn run_lists_outputs_and_toplevels_through_backend() {
    let mut backend = FakeBackend::new();

    for (cmd, expected_substring) in [
        (Command::ListOutputs, "DP-1\n"),
        (Command::ListOutputsInfo, "description: Primary"),
        (Command::ListOutputsJson, "\"name\": \"DP-1\""),
        (Command::ListToplevels, "identifier: \"tl-1\""),
        (Command::ListToplevelsJson, "\"app_id\": \"foot\""),
    ] {
        let settings = Settings {
            command: cmd,
            ..Settings::default()
        };
        let mut out = Vec::new();
        run(&settings, &mut backend, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(expected_substring), "{text}");
    }
}

#[cfg(feature = "color_picker")]
#[test]
fn run_color_picker_writes_formatted_pixel() {
    let mut backend = FakeBackend::new();
    let settings = Settings {
        command: Command::ColorPicker(ColorFormat::Hex),
        ..Settings::default()
    };
    let mut out = Vec::new();
    run(&settings, &mut backend, &mut out).unwrap();
    assert_eq!(String::from_utf8(out).unwrap(), "#0a141e\n");
}

#[test]
fn run_screenshot_sleeps_writes_file_stdout_clipboard_and_notifies() {
    let mut backend = FakeBackend::new();
    let settings = Settings {
        command: Command::Screenshot(CaptureMode::All),
        delay: Some(150),
        encoding: EncodingFormat::Png,
        file: Some(PathBuf::from("/tmp/shot.png")),
        stdout_print: true,
        #[cfg(feature = "clipboard")]
        clipboard: true,
        #[cfg(feature = "notifications")]
        notifications: true,
        ..Settings::default()
    };
    let mut out = Vec::new();
    run(&settings, &mut backend, &mut out).unwrap();

    assert_eq!(backend.slept, vec![Duration::from_millis(150)]);
    assert_eq!(backend.written_files.len(), 1);
    assert_eq!(backend.written_files[0].0, PathBuf::from("/tmp/shot.png"));
    assert!(out.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']));
    #[cfg(feature = "clipboard")]
    assert_eq!(
        backend.clipboard_copies,
        vec![(EncodingFormat::Png, out.len())]
    );
    #[cfg(feature = "notifications")]
    assert!(backend.success_notified);
}

#[test]
fn run_screenshot_failure_notifies_and_propagates_error() {
    let mut backend = FakeBackend::new();
    backend.capture_err = Some("missing output".to_string());
    let settings = Settings {
        command: Command::Screenshot(CaptureMode::Output("NOPE".to_string())),
        #[cfg(feature = "notifications")]
        notifications: true,
        ..Settings::default()
    };
    let mut out = Vec::new();
    let err = run(&settings, &mut backend, &mut out).unwrap_err();
    assert!(err.to_string().contains("missing output"));
    #[cfg(feature = "notifications")]
    assert!(backend.failure_notified);
}

#[test]
fn broken_pipe_on_stdout_maps_to_app_error_broken_pipe() {
    let mut backend = FakeBackend::new();
    let settings = Settings {
        command: Command::ListOutputs,
        ..Settings::default()
    };
    let err = run(&settings, &mut backend, &mut BrokenPipeWriter).unwrap_err();
    assert!(matches!(err, AppError::BrokenPipe));
}

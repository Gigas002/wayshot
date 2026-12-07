//! The application: completions, or a selection printed in its format. The compositor is
//! a port ([`Compositor`]), stdin and the outputs are given, so tests run it without a
//! process or a display.

use std::io::{self, Read, Write};

use libwaysip::error::{BoxInfoError, WaySipError};
use libwaysip::{AreaInfo, SelectionType, WaySip};
use thiserror::Error;

use crate::settings::{Command, Mode, Selection, Settings};
use crate::{boxes, format};

#[cfg(test)]
mod tests;

/// Why the program failed (exit 1). The messages are the ones waysip has always printed.
#[derive(Debug, Error)]
pub(crate) enum AppError {
    /// `-r` with stdin a terminal.
    #[error("No piped stdin, please pipe a list of boxes to stdin")]
    NoStdin,
    /// `-r` and stdin couldn't be read.
    #[error("cannot read the boxes from stdin: {0}")]
    ReadStdin(io::Error),
    /// `-r` with nothing on stdin.
    #[error("Stdin is empty, please provide a list of boxes in the format `x,y WIDTHxHEIGHT`")]
    EmptyStdin,
    /// `-r` with a line that isn't a box.
    #[error("Err: {0}")]
    Boxes(#[from] BoxInfoError),
    /// Esc, or a click outside every box. Exits 1 like slurp, so `waysip && grim -g ...`
    /// stops.
    #[error("Selection canceled")]
    Canceled,
    /// The selection couldn't run.
    #[error("Error: {0}")]
    Selection(#[from] WaySipError),
    /// stdout couldn't be written (other than closed).
    #[error("cannot write the output: {0}")]
    Output(io::Error),
}

/// stdin, and whether it is a terminal.
pub(crate) struct Stdin<R> {
    pub reader: R,
    pub terminal: bool,
}

/// What the program needs of the compositor.
pub(crate) trait Compositor {
    /// Runs `sip`, with each output's screen frozen behind it when `freeze`.
    fn select(&mut self, sip: WaySip, freeze: bool) -> Result<Option<AreaInfo>, WaySipError>;
}

/// The compositor `WAYLAND_DISPLAY` names.
pub(crate) struct Wayland;

impl Compositor for Wayland {
    fn select(&mut self, sip: WaySip, freeze: bool) -> Result<Option<AreaInfo>, WaySipError> {
        #[cfg(feature = "freeze")]
        if freeze && let Some(provider) = crate::freeze::capture_backgrounds() {
            return sip.with_background_provider(provider).get();
        }
        let _ = freeze;
        sip.get()
    }
}

/// The selection `selection` asks for, with the predefined `boxes` (`-r`).
pub(crate) fn request(selection: &Selection, boxes: Option<Vec<libwaysip::BoxInfo>>) -> WaySip {
    let style = &selection.style;
    let mut sip = WaySip::new()
        .with_selection_type(selection.mode.selection_type())
        .with_background_color(style.background_color)
        .with_border_text_color(style.border_text_color)
        .with_foreground_color(style.foreground_color)
        .with_box_color(style.box_color)
        .with_border_weight(style.border_weight)
        .with_font_size(style.font_size)
        .with_font_name(style.font_name.clone());
    if let Some(boxes) = boxes {
        sip = sip.with_predefined_boxes(boxes);
    }
    if let Some((width, height)) = selection.aspect_ratio {
        sip = sip.with_aspect_ratio(width, height);
    }
    if let Some(key) = selection.edit {
        sip = sip.with_edit_selection();
        if let Some(key) = key {
            sip = sip.with_confirm_key(key);
        }
    }
    #[cfg(feature = "benchmark")]
    if selection.bench {
        sip = sip.with_bench();
    }
    sip
}

/// Runs `settings`: output to `out`, diagnostics (`--bench`) to `diag`. A closed `out`
/// (`waysip | head -c0`) is not an error.
///
/// # Errors
///
/// [`AppError`]: the boxes on stdin, a canceled or failed selection, writing the output.
pub(crate) fn run<R: Read>(
    settings: &Settings,
    stdin: Stdin<R>,
    compositor: &mut impl Compositor,
    out: &mut impl Write,
    diag: &mut impl Write,
) -> Result<(), AppError> {
    #[cfg_attr(
        not(feature = "completions"),
        allow(clippy::infallible_destructuring_match)
    )]
    let selection = match &settings.command {
        #[cfg(feature = "completions")]
        Command::Completions(shell) => {
            crate::completions::write(*shell, out);
            return Ok(());
        }
        Command::Select(selection) => selection,
    };
    let boxes = match selection.mode {
        Mode::Boxes => Some(read_boxes(stdin)?),
        _ => None,
    };
    let info = compositor
        .select(request(selection, boxes), selection.freeze)?
        .ok_or(AppError::Canceled)?;

    #[cfg(feature = "benchmark")]
    if selection.bench {
        let _ = crate::bench::report(
            selection.mode.selection_type(),
            &info.timestamps_total,
            diag,
        );
    }
    let _ = &diag;

    let screen = match selection.mode {
        Mode::DimensionsOrOutput => info.effective_selection_type == Some(SelectionType::Screen),
        Mode::Screen => true,
        Mode::Point | Mode::Area | Mode::Boxes => false,
    };
    let text = format::apply(&info, &selection.format, screen);
    match out.write_all(text.as_bytes()).and_then(|()| out.flush()) {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => Err(AppError::Output(e)),
        _ => Ok(()),
    }
}

/// The boxes piped to stdin.
fn read_boxes<R: Read>(mut stdin: Stdin<R>) -> Result<Vec<libwaysip::BoxInfo>, AppError> {
    if stdin.terminal {
        return Err(AppError::NoStdin);
    }
    let mut input = String::new();
    stdin
        .reader
        .read_to_string(&mut input)
        .map_err(AppError::ReadStdin)?;
    if input.trim().is_empty() {
        return Err(AppError::EmptyStdin);
    }
    Ok(boxes::parse(&input)?)
}

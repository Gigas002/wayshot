//! What waysip does, resolved from the command line over the defaults. Bad values are
//! usage errors (exit 2), with the messages waysip has always printed.

use libwaysip::{Color, SelectionType, Style};
use thiserror::Error;

use crate::cli::Cli;
#[cfg(feature = "completions")]
use crate::completions::Shell;
use crate::format;

#[cfg(test)]
mod tests;

/// What to select. Without a mode flag, an area, like `-d` (and like slurp).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// `-p`.
    Point,
    /// `-d`, or nothing.
    Area,
    /// `-o` or `-i`.
    Screen,
    /// `-d -o`: a click selects the output, a drag an area.
    DimensionsOrOutput,
    /// `-r`: one of the boxes on stdin.
    Boxes,
}

impl Mode {
    /// The selection libwaysip runs.
    pub(crate) fn selection_type(self) -> SelectionType {
        match self {
            Mode::Point => SelectionType::Point,
            Mode::Area => SelectionType::Area,
            Mode::Screen => SelectionType::Screen,
            Mode::DimensionsOrOutput => SelectionType::DimensionsOrOutput,
            Mode::Boxes => SelectionType::PredefinedBoxes,
        }
    }
}

/// What to do.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Command {
    /// Select, and print it.
    Select(Box<Selection>),
    /// Print a shell's completion script.
    #[cfg(feature = "completions")]
    Completions(Shell),
}

/// A selection to run and how to print it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Selection {
    pub mode: Mode,
    pub style: Style,
    pub aspect_ratio: Option<(f64, f64)>,
    /// `-e`: edit before confirming, with this confirm key (Enter without one).
    pub edit: Option<Option<u32>>,
    /// The output format.
    pub format: String,
    /// `--freeze`.
    pub freeze: bool,
    /// `--bench`.
    pub bench: bool,
}

/// Everything waysip needs from its flags.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Settings {
    pub command: Command,
    /// `--log-level`.
    #[cfg(feature = "logger")]
    pub log_level: tracing::Level,
}

/// A flag with a value that can't be used.
#[derive(Debug, Error, PartialEq)]
pub(crate) enum UsageError {
    /// A colour that isn't `#rrggbbaa`.
    #[error("Err: {0}")]
    Color(String),
    /// `-w` that isn't a finite non-negative number.
    #[error("Invalid border weight, use -w <n> to set it")]
    BorderWeight,
    /// `-S` that isn't a positive font size within a valid range.
    #[error("Invalid font size, use -S <n> with a positive integer")]
    FontSize,
    /// `-a` without one `:`.
    #[error("Invalid aspect ratio format, use -a <width:height>")]
    AspectFormat,
    /// `-a`'s width isn't a number.
    #[error("Invalid width in aspect ratio")]
    AspectWidth,
    /// `-a`'s height isn't a number.
    #[error("Invalid height in aspect ratio")]
    AspectHeight,
    /// `-a` with a side that isn't a positive number.
    #[error("Invalid aspect ratio, width and height must be positive numbers")]
    AspectNotPositive,
}

fn color(value: Option<&String>, default: Color) -> Result<Color, UsageError> {
    value.map_or(Ok(default), |hex| {
        Color::hex_to_color(hex.clone()).map_err(|e| UsageError::Color(e.to_string()))
    })
}

/// `width:height`, both positive.
pub(crate) fn parse_aspect_ratio(value: &str) -> Result<(f64, f64), UsageError> {
    let parts: Vec<&str> = value.split(':').collect();
    let [width, height] = parts[..] else {
        return Err(UsageError::AspectFormat);
    };
    let width = width.parse::<f64>().map_err(|_| UsageError::AspectWidth)?;
    let height = height
        .parse::<f64>()
        .map_err(|_| UsageError::AspectHeight)?;
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(UsageError::AspectNotPositive);
    }
    Ok((width, height))
}

/// The settings `cli` asks for, over the defaults.
///
/// # Errors
///
/// The first flag whose value can't be used, in the order waysip has always checked them:
/// the colours (`-b`, `-c`, `-s`, `-B`), `-w`, `-a`.
pub(crate) fn resolve(cli: &Cli) -> Result<Settings, UsageError> {
    #[cfg(feature = "logger")]
    let log_level = cli.log_level.unwrap_or(tracing::Level::INFO);

    #[cfg(feature = "completions")]
    if let Some(shell) = cli.completions {
        return Ok(Settings {
            command: Command::Completions(shell),
            #[cfg(feature = "logger")]
            log_level,
        });
    }

    let defaults = Style::default();
    let mut style = Style {
        background_color: color(cli.background.as_ref(), defaults.background_color)?,
        // `-c` is the border and text colour, `-s` fills the selection (as in slurp);
        // libwaysip calls the selection's fill the foreground.
        border_text_color: color(cli.border_color.as_ref(), defaults.border_text_color)?,
        foreground_color: color(cli.selection_color.as_ref(), defaults.foreground_color)?,
        box_color: color(cli.box_color.as_ref(), defaults.box_color)?,
        ..defaults
    };
    if let Some(weight) = &cli.border_weight {
        let parsed: f64 = weight.parse().map_err(|_| UsageError::BorderWeight)?;
        if !(parsed.is_finite() && parsed >= 0.0) {
            return Err(UsageError::BorderWeight);
        }
        style.border_weight = parsed;
    }
    if let Some(size) = cli.font_size {
        if size <= 0 || size.checked_mul(1024).is_none() {
            return Err(UsageError::FontSize);
        }
        style.font_size = size;
    }
    if let Some(name) = &cli.font_name {
        style.font_name.clone_from(name);
    }
    let aspect_ratio = cli
        .aspect_ratio
        .as_deref()
        .map(parse_aspect_ratio)
        .transpose()?;

    let mode = if cli.boxes {
        Mode::Boxes
    } else if cli.point {
        Mode::Point
    } else if cli.dimensions && cli.output {
        Mode::DimensionsOrOutput
    } else if cli.output || cli.screen {
        Mode::Screen
    } else {
        Mode::Area
    };
    let format = if cli.screen {
        format::SCREEN_INFO.to_string()
    } else {
        cli.format.clone()
    };

    Ok(Settings {
        command: Command::Select(Box::new(Selection {
            mode,
            style,
            aspect_ratio,
            edit: cli.edit_selection.then_some(cli.edit_selection_key),
            format,
            #[cfg(feature = "freeze")]
            freeze: cli.freeze,
            #[cfg(not(feature = "freeze"))]
            freeze: false,
            #[cfg(feature = "benchmark")]
            bench: cli.bench,
            #[cfg(not(feature = "benchmark"))]
            bench: false,
        })),
        #[cfg(feature = "logger")]
        log_level,
    })
}

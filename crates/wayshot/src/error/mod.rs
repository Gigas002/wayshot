//! Structured error types for configuration, CLI usage, and runtime execution.

use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[cfg(test)]
mod tests;

/// Errors raised while loading or validating the TOML configuration file (exit code 2).
#[derive(Debug, Error)]
pub(crate) enum ConfigError {
    /// An explicit `--config` path does not exist.
    #[error("config file {} not found", .0.display())]
    NotFound(PathBuf),
    /// Reading the config file failed.
    #[error("{}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// The file is not valid TOML or contains an unknown key or wrong type.
    #[error("{}: {message}", path.display())]
    Parse { path: PathBuf, message: String },
    /// A parsed value is outside the set of accepted values.
    #[error("{}: {message}", path.display())]
    InvalidValue { path: PathBuf, message: String },
}

/// Errors raised while resolving CLI arguments and config into runtime settings (exit code 2).
#[derive(Debug, Error)]
pub(crate) enum UsageError {
    /// `--geometry-string` could not be parsed as `"x,y widthxheight"`.
    #[error("invalid --geometry-string: {0}")]
    InvalidGeometry(String),
    /// `--file-name-format` (or `[file] name_format`) has an invalid `strftime` directive.
    #[error("invalid file name format '{format}': {reason}")]
    InvalidFileNameFormat { format: String, reason: String },
    /// A path names an environment variable (or `~`, `HOME`) that isn't set.
    #[error("'{path}' names ${name}, which is not set")]
    UnsetVariable { path: String, name: String },
    /// `-` was given as FILE; stdout has its own flag.
    #[error("FILE '-' is not stdout any more; use --stdout")]
    DashFile,
}

/// Errors raised during Wayland capture, encoding, or delivery (exit code 1; `BrokenPipe` exits 0).
#[derive(Debug, Error)]
pub(crate) enum AppError {
    /// Error from `waycapture-wayland` (Wayland connection, protocol, or capture failure).
    #[error(transparent)]
    Wayland(#[from] wayshot_app::CaptureError),
    /// Capturing through KWin's ScreenShot2 failed.
    #[cfg(feature = "kwin")]
    #[error(transparent)]
    KWin(#[from] wayshot_app::KWinError),
    /// Image encoding failed.
    #[error(transparent)]
    Encode(#[from] wayshot_app::EncodeError),
    /// Writing the encoded image to disk failed.
    #[error("failed to write screenshot to {}: {source}", path.display())]
    WriteFile {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    /// General I/O error (e.g. writing to stdout).
    #[error(transparent)]
    Io(#[from] io::Error),
    /// JSON serialization failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Interactive selection (waysip or fuzzy chooser) failed or was cancelled.
    #[error("{0}")]
    Selection(String),
    /// Requested output or toplevel target was not found.
    #[error("{0}")]
    NotFound(String),
    /// Downstream stdout consumer closed the pipe (mapped to exit code 0).
    #[error("broken pipe")]
    BrokenPipe,
}

impl From<wayshot_app::Error> for AppError {
    fn from(error: wayshot_app::Error) -> Self {
        match error {
            wayshot_app::Error::Wayland(e) => Self::Wayland(e),
            #[cfg(feature = "kwin")]
            wayshot_app::Error::KWin(e) => Self::KWin(e),
            wayshot_app::Error::Encode(e) => Self::Encode(e),
            wayshot_app::Error::NotFound(message) => Self::NotFound(message),
            wayshot_app::Error::Write(e) => map_io(e),
        }
    }
}

/// Maps an I/O error to [`AppError`], converting `ErrorKind::BrokenPipe` to [`AppError::BrokenPipe`].
pub(crate) fn map_io(err: io::Error) -> AppError {
    if err.kind() == io::ErrorKind::BrokenPipe {
        AppError::BrokenPipe
    } else {
        AppError::Io(err)
    }
}

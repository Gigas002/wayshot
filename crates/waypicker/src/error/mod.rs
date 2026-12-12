//! What can go wrong, and the exit code for it.

use std::io;

/// waypicker failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RunError {
    /// The point is missing or malformed (exit code 2).
    #[error("{0}")]
    Usage(String),
    /// The point couldn't be read or the color written (exit code 1).
    #[error(transparent)]
    Io(#[from] io::Error),
    /// Capturing the pixel failed (exit code 1).
    #[error(transparent)]
    Pick(#[from] waypicker_app::Error),
}

impl RunError {
    /// 2 for bad usage, 1 for everything else.
    pub(crate) fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) => 2,
            Self::Io(_) | Self::Pick(_) => 1,
        }
    }
}

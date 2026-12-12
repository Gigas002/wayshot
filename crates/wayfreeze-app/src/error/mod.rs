//! What can go wrong.

use std::ffi::OsString;

/// Freezing or running the command failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Connecting or capturing failed.
    #[error(transparent)]
    Capture(#[from] waycapture_wayland::Error),
    /// Capturing through KWin's ScreenShot2 failed.
    #[cfg(feature = "kwin")]
    #[error(transparent)]
    KWin(#[from] waycapture_kwin::Error),
    /// Showing the captures failed.
    #[error(transparent)]
    Freeze(#[from] wayfreeze_wayland::Error),
    /// The command couldn't be started.
    #[error("cannot run {}: {source}", command.to_string_lossy())]
    Spawn {
        /// The program.
        command: OsString,
        /// Why.
        #[source]
        source: std::io::Error,
    },
}

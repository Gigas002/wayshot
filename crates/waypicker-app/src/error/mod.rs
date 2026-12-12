//! The use case's errors.

/// Picking a color failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Capturing over Wayland failed (connection, protocol, no output at the point).
    #[error(transparent)]
    Capture(#[from] waycapture_wayland::Error),
    /// Capturing through KWin's ScreenShot2 failed.
    #[cfg(feature = "kwin")]
    #[error(transparent)]
    KWin(#[from] waycapture_kwin::Error),
    /// No output has the point.
    #[error("no output has the point {0}")]
    NoOutputAt(waycapture_core::Position),
    /// The capture held no pixel.
    #[error("the capture at {0} held no pixel")]
    Empty(waycapture_core::Position),
}

//! The use case's errors.

/// Picking a color failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Capturing over Wayland failed (connection, protocol, no output at the point).
    #[error(transparent)]
    Capture(#[from] waycapture_wayland::Error),
    /// The capture held no pixel.
    #[error("the capture at {0} held no pixel")]
    Empty(waycapture_core::Position),
}

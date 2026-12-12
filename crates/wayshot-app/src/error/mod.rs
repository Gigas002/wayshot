//! The use case's errors.

/// A screenshot failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Capturing over Wayland failed (connection, protocol, capture or composing).
    #[error(transparent)]
    Wayland(#[from] waycapture_wayland::Error),
    /// Capturing through KWin's ScreenShot2 failed.
    #[cfg(feature = "kwin")]
    #[error(transparent)]
    KWin(#[from] waycapture_kwin::Error),
    /// Encoding the image failed.
    #[error(transparent)]
    Encode(#[from] wayshot_core::EncodeError),
    /// No output or window matched the request.
    #[error("{0}")]
    NotFound(String),
    /// Writing the encoded image failed.
    #[error("failed to write the screenshot: {0}")]
    Write(#[source] std::io::Error),
}

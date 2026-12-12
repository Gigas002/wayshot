//! Error types for `waycapture-wayland`.

use std::{io, result};

#[cfg(feature = "dmabuf")]
use drm::buffer::UnrecognizedFourcc;
#[cfg(feature = "dmabuf")]
use gbm::InvalidFdError;
#[cfg(feature = "egl")]
use r_egl_wayland::r_egl as egl;
use thiserror::Error;
use waycapture_core::CoreError;
use wayland_client::{
    ConnectError, DispatchError, WEnum,
    globals::{BindError, GlobalError},
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::FailureReason;

#[cfg(test)]
mod tests;

/// Convenience `Result` alias using [`enum@Error`].
pub type Result<T, E = Error> = result::Result<T, E>;

/// Errors that can occur during Wayland screen capture or screencast operations.
#[derive(Error, Debug)]
pub enum Error {
    /// No outputs were supplied or matched the capture region.
    #[error("no outputs supplied")]
    NoOutputs,
    /// The frame pixel buffer is smaller than the declared dimensions and stride require.
    #[error("image buffer is not big enough")]
    BufferTooSmall,
    /// The captured pixel format cannot be represented as a supported image color type.
    #[error("image color type not supported")]
    InvalidColor,
    /// Underlying operating-system I/O error.
    #[error("IO error: {0}")]
    Io(#[from] io::Error),
    /// Wayland event queue dispatch failed.
    #[error("dispatch error: {0}")]
    Dispatch(#[from] DispatchError),
    /// Binding a required Wayland global failed.
    #[error("bind error: {0}")]
    Bind(#[from] BindError),
    /// Listing Wayland globals failed.
    #[error("global error: {0}")]
    Global(#[from] GlobalError),
    /// Connecting to the Wayland compositor failed.
    #[error("connect error: {0}")]
    Connect(#[from] ConnectError),
    /// The compositor reported that frame capture failed.
    #[error("framecopy failed")]
    FramecopyFailed,
    /// The compositor reported a specific `ext-image-copy-capture` failure reason.
    #[error("framecopy failed with reason {0:?}")]
    FramecopyFailedWithReason(WEnum<FailureReason>),
    /// None of the compositor's advertised buffer formats are supported.
    #[error("No supported buffer format")]
    NoSupportedBufferFormat,
    /// A required Wayland protocol global is missing from the compositor.
    #[error("Cannot find required wayland protocol: {0}")]
    ProtocolNotFound(String),
    /// The user-provided freeze selection callback returned an error.
    #[error("error occurred in freeze callback: {0}")]
    FreezeCallbackError(String),
    /// DMA-BUF capture was requested without initializing DMA-BUF support.
    #[error(
        "dmabuf configuration not initialized. Did you not use Wayshot::from_connection_with_dmabuf()?"
    )]
    NoDMAStateError,
    /// The compositor advertised an unrecognized DRM fourcc format code.
    #[cfg(feature = "dmabuf")]
    #[error("dmabuf color format provided by compositor is invalid")]
    UnrecognizedColorCode(#[from] UnrecognizedFourcc),
    /// An EGL API call failed.
    #[cfg(feature = "egl")]
    #[error("EGL error: {0}")]
    EGLError(#[from] egl::Error),
    /// `glEGLImageTargetTexture2DOES` could not be resolved.
    #[cfg(feature = "egl")]
    #[error("No EGLImageTargetTexture2DOES function located, this extension may not be supported")]
    EGLImageToTexProcNotFoundError,
    /// Capture failed with a descriptive message.
    #[error("Capture failed: {0}")]
    CaptureFailed(String),
    /// Requested operation is unsupported by the compositor or configuration.
    #[error("Unsupported for some reason: {0}")]
    Unsupported(String),
    /// Pixel coordinates were out of bounds of the target image.
    #[error("Image index ({0}, {1}) out of bound")]
    ImageIndexOutOfBounds(u32, u32),
    /// A GBM plane file descriptor could not be exported.
    #[cfg(feature = "dmabuf")]
    #[error("Fd does not exist")]
    InvalidFd(#[from] InvalidFdError),
}

impl From<CoreError> for Error {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::NoOutputs => Self::NoOutputs,
            CoreError::BufferTooSmall => Self::BufferTooSmall,
            CoreError::InvalidGeometry(msg) => Self::CaptureFailed(msg),
        }
    }
}

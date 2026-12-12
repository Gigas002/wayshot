//! What can go wrong while freezing.

/// Freezing failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The compositor lacks a protocol freezing needs (`wl_compositor`, `zwlr_layer_shell_v1`).
    #[error("the compositor lacks {0}")]
    MissingProtocol(String),
    /// The connection broke while freezing.
    #[error("Wayland dispatch failed: {0}")]
    Dispatch(#[from] wayland_client::DispatchError),
    /// The compositor's globals couldn't be listed.
    #[error("cannot list the compositor's globals: {0}")]
    Globals(#[from] wayland_client::globals::GlobalError),
    /// An image's bytes don't fill its size (the output's name).
    #[error("the image of output {0} is smaller than its size")]
    Image(String),
    /// An image isn't 8-bit RGB with a fourth byte (the output's name).
    #[error("the image of output {0} isn't in a format that can be shown")]
    Format(String),
    /// Shared memory for an image couldn't be made.
    #[error(transparent)]
    Shm(#[from] waycapture_wayland::shm::ShmError),
    /// An output was removed before its surface was configured.
    #[error("the layer surface of output {0} was closed before it was shown")]
    Closed(String),
}

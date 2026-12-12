//! What goes wrong in a capture session.

use wayland_client::DispatchError;
use wayland_client::backend::WaylandError;

/// A capture session that failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The compositor lacks a global the session needs.
    #[error("the compositor has no {0}")]
    MissingProtocol(&'static str),
    /// Reading or dispatching Wayland events failed.
    #[error("Wayland dispatch failed: {0}")]
    Dispatch(#[from] DispatchError),
    /// The connection to the compositor failed.
    #[error("the Wayland connection failed: {0}")]
    Connection(#[from] WaylandError),
    /// Waiting for the connection failed.
    #[error("waiting for the Wayland connection failed: {0}")]
    Wait(#[from] std::io::Error),
    /// The compositor stopped the session (the output went away).
    #[error("the compositor stopped the capture session")]
    Stopped,
}

/// A capture session's result.
pub type Result<T> = std::result::Result<T, Error>;

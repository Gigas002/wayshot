//! What can go wrong talking to the compositor.

use thiserror::Error;
use wayland_client::{DispatchError, globals::BindError};

#[cfg(test)]
mod tests;

/// A failure of the connection, a missing protocol, or a buffer that couldn't be made.
#[derive(Debug, Error)]
pub enum WaylandError {
    /// No compositor to connect to, or its globals couldn't be read.
    #[error("cannot connect to the compositor: {0}")]
    Connect(String),
    /// The connection failed while waiting for events.
    #[error("the Wayland connection failed: {0}")]
    Dispatch(#[from] DispatchError),
    /// The compositor lacks a protocol waysip needs.
    #[error("the compositor lacks a protocol waysip needs: {0}")]
    Protocol(#[from] BindError),
    /// Neither the cursor-shape protocol nor a cursor theme.
    #[error("cannot set the cursor: no cursor-shape protocol and no cursor theme")]
    Cursor,
    /// Shared memory for a surface's pixels couldn't be made.
    #[error("cannot make a {width}x{height} buffer: {source}")]
    Buffer {
        /// Pixels across.
        width: i32,
        /// Pixels down.
        height: i32,
        /// Why.
        source: std::io::Error,
    },
    /// The caller couldn't make a canvas over a buffer.
    #[error("cannot draw on output {output}: {reason}")]
    Canvas {
        /// The output's index.
        output: usize,
        /// Why.
        reason: String,
    },
}

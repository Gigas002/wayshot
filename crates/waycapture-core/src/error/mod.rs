//! Domain errors for `waycapture-core`.

use thiserror::Error;

#[cfg(test)]
mod tests;

/// Errors returned by pure domain operations in `waycapture-core`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CoreError {
    /// No outputs were provided where at least one is required.
    #[error("no outputs supplied")]
    NoOutputs,
    /// The input pixel buffer is smaller than the declared dimensions and stride require.
    #[error("image buffer is not big enough")]
    BufferTooSmall,
    /// A slurp-style geometry string (`x,y widthxheight`) could not be parsed.
    #[error("invalid geometry: {0}")]
    InvalidGeometry(String),
}

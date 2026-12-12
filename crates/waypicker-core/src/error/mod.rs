//! The domain's errors.

/// Input waypicker can't use; the message names it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The point isn't `X,Y` or `X,Y WxH`.
    #[error("invalid point: {0}")]
    InvalidPoint(String),
    /// The format name is none of waypicker's.
    #[error("unknown color format '{0}' (plain, hex, hexalpha, rgb, rgba, hsl)")]
    UnknownFormat(String),
}

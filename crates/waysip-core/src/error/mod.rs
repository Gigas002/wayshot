//! The errors of parsing what the user gives: colours and boxes.

use thiserror::Error;

/// A colour that isn't `#rrggbbaa`.
#[derive(Debug, Error)]
pub enum ColorError {
    /// Not eight hex digits, with or without a `#`.
    #[error("Invalid color format `{0}`, expected `#rrggbbaa/rrggbbaa`")]
    InvalidColorFormat(String),
    /// A pair of digits that isn't a byte.
    #[error("Invalid color value: {0}")]
    ParseIntError(#[from] std::num::ParseIntError),
}

/// A box that isn't `x,y WIDTHxHEIGHT`.
#[derive(Debug, Error)]
pub enum BoxInfoError {
    /// A word, the comma or the `x` is missing.
    #[error("Invalid box: {0}")]
    Syntax(#[from] waycapture_core::CoreError),
    /// A coordinate or size that isn't finite, or a negative size.
    #[error("Invalid string format for Box `{0}`, expected `x,y WIDTHxHEIGHT`")]
    InvalidBoxString(String),
    /// A coordinate or a size that isn't a number.
    #[error("Invalid box info value: {0}")]
    ParseFloatError(#[from] std::num::ParseFloatError),
}

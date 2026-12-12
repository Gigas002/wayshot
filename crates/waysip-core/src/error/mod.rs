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
    /// Fewer than two words.
    #[error("Invalid string format for Box `{0}`, expected `x,y WIDTHxHEIGHT`")]
    InvalidBoxString(String),
    /// The first word has no comma.
    #[error("Invalid box coordinates string `{0}`, expected `x,y`")]
    InvalidBoxCoordsString(String),
    /// The second word has no `x`.
    #[error("Invalid box size string `{0}`, expected `WIDTHxHEIGHT`")]
    InvalidBoxSizeString(String),
    /// A coordinate or a size that isn't a number.
    #[error("Invalid box info value: {0}")]
    ParseFloatError(#[from] std::num::ParseFloatError),
}

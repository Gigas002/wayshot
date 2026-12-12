//! The point to pick, as text.

use waycapture_core::{Position, split_slurp_geometry};

use crate::Error;

#[cfg(test)]
mod tests;

/// The point in `text`: `X,Y`, or a slurp geometry `X,Y WxH` (what `waysip -p` prints),
/// whose top-left corner it is. Surrounding whitespace is ignored.
pub fn parse_point(text: &str) -> Result<Position, Error> {
    let text = text.trim();
    let (x, y) = if text.contains(char::is_whitespace) {
        let parts = split_slurp_geometry(text).map_err(|e| Error::InvalidPoint(e.to_string()))?;
        if !parts.label.is_empty() {
            return Err(Error::InvalidPoint(format!(
                "unexpected text after the size: '{}'",
                parts.label
            )));
        }
        (parts.x, parts.y)
    } else {
        text.split_once(',').ok_or_else(|| {
            Error::InvalidPoint(format!("expected 'X,Y' or 'X,Y WxH', got '{text}'"))
        })?
    };
    let coordinate = |name: &str, value: &str| {
        value
            .trim()
            .parse::<i32>()
            .map_err(|_| Error::InvalidPoint(format!("invalid {name} coordinate: '{value}'")))
    };
    Ok(Position {
        x: coordinate("x", x)?,
        y: coordinate("y", y)?,
    })
}

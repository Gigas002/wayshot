//! The pick use case.

use waypicker_core::{ColorOutput, PixelSource, Position};

use crate::Error;

#[cfg(test)]
mod tests;

/// The color of the pixel at `point`, in `format`, without a trailing newline.
pub fn pick<S>(source: &mut S, point: Position, format: ColorOutput) -> Result<String, Error>
where
    S: PixelSource,
    Error: From<S::Error>,
{
    Ok(source.pixel(point)?.format(format))
}

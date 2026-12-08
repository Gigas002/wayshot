//! Colour picker formatting (`--color`), delegating conversion/formatting to `wayshot-core`.

use std::io::Write;

use wayshot_core::format_pixel;

use crate::cli::ColorFormat;
use crate::error::{AppError, map_io};

#[cfg(test)]
mod tests;

/// Formats `rgba` according to `format` and writes it with a trailing newline to `out`.
pub(crate) fn write_color(
    rgba: [u8; 4],
    format: ColorFormat,
    out: &mut impl Write,
) -> Result<(), AppError> {
    writeln!(out, "{}", format_pixel(rgba, format.to_core())).map_err(map_io)?;
    out.flush().map_err(map_io)?;
    Ok(())
}

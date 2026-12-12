//! Screenshot file names from a `strftime` format.

use jiff::ZonedDateTime;

use crate::encoding::EncodingFormat;

#[cfg(test)]
mod tests;

/// Built-in `strftime` format for auto-named screenshots.
pub const DEFAULT_FILE_NAME_FORMAT: &str = "wayshot-%Y_%m_%d-%H_%M_%S";

/// A file name format has an invalid `strftime` directive.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid file name format '{format}': {reason}")]
pub struct FileNameError {
    /// The format as given.
    pub format: String,
    /// What is wrong with it.
    pub reason: String,
}

/// The name of a screenshot taken at `time`: `format` expanded (`strftime`), then
/// `.{encoding}`.
pub fn file_name(
    format: &str,
    encoding: EncodingFormat,
    time: &ZonedDateTime,
) -> Result<String, FileNameError> {
    let name = jiff::fmt::strtime::format(format, time).map_err(|e| FileNameError {
        format: format.to_string(),
        reason: e.to_string(),
    })?;
    Ok(format!("{name}.{encoding}"))
}

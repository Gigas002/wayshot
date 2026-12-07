//! `-r`: the predefined boxes, one `x,y WIDTHxHEIGHT [label]` a line on stdin.

use libwaysip::BoxInfo;
use libwaysip::error::BoxInfoError;

#[cfg(test)]
mod tests;

/// One box per line; blank lines (such as a trailing one) are skipped.
///
/// # Errors
///
/// The first line that isn't a box.
pub(crate) fn parse(input: &str) -> Result<Vec<BoxInfo>, BoxInfoError> {
    input
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(BoxInfo::get_box_from_str)
        .collect()
}

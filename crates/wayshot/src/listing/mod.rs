//! Output and toplevel listing DTOs and formatters.

use std::io::Write;

use serde::Serialize;

use crate::error::{AppError, map_io};

#[cfg(test)]
mod tests;

/// Logical 2D coordinate serialized in JSON output listings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PositionInfo {
    /// X coordinate.
    pub(crate) x: i32,
    /// Y coordinate.
    pub(crate) y: i32,
}

/// 2D dimensions serialized in JSON output listings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SizeInfo<T = u32> {
    /// Width.
    pub(crate) width: T,
    /// Height.
    pub(crate) height: T,
}

/// Output metadata serialized by `--list-outputs-json` and formatted by `--list-outputs*`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct DisplayInfo {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) size: SizeInfo,
    pub(crate) logical_size: SizeInfo,
    pub(crate) position: PositionInfo,
}

/// Active toplevel window metadata serialized by `--list-toplevels-json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct ToplevelInfo {
    pub(crate) title: String,
    pub(crate) app_id: String,
    pub(crate) identifier: String,
}

impl ToplevelInfo {
    /// Formats `"app_id: \"...\", title: \"...\", identifier: \"...\""`.
    pub(crate) fn id_title_identifier(&self) -> String {
        format!(
            "app_id: \"{}\", title: \"{}\", identifier: \"{}\"",
            self.app_id, self.title, self.identifier
        )
    }
}

pub(crate) fn write_outputs(outputs: &[DisplayInfo], out: &mut impl Write) -> Result<(), AppError> {
    for output in outputs {
        writeln!(out, "{}", output.name).map_err(map_io)?;
    }
    out.flush().map_err(map_io)?;
    Ok(())
}

pub(crate) fn write_outputs_info(
    outputs: &[DisplayInfo],
    out: &mut impl Write,
) -> Result<(), AppError> {
    for output in outputs {
        writeln!(out, "{}", output.name).map_err(map_io)?;
        writeln!(out, "description: {}", output.description).map_err(map_io)?;
        writeln!(
            out,
            "    Size: {},{}",
            output.size.width, output.size.height
        )
        .map_err(map_io)?;
        writeln!(
            out,
            "    LogicSize: {}, {}",
            output.logical_size.width, output.logical_size.height
        )
        .map_err(map_io)?;
        writeln!(
            out,
            "    Position: {}, {}",
            output.position.x, output.position.y
        )
        .map_err(map_io)?;
    }
    out.flush().map_err(map_io)?;
    Ok(())
}

pub(crate) fn write_outputs_json(
    outputs: &[DisplayInfo],
    out: &mut impl Write,
) -> Result<(), AppError> {
    let json = serde_json::to_string_pretty(outputs)?;
    writeln!(out, "{json}").map_err(map_io)?;
    out.flush().map_err(map_io)?;
    Ok(())
}

pub(crate) fn write_toplevels(
    toplevels: &[ToplevelInfo],
    out: &mut impl Write,
) -> Result<(), AppError> {
    for tl in toplevels {
        writeln!(out, "{}", tl.id_title_identifier()).map_err(map_io)?;
    }
    out.flush().map_err(map_io)?;
    Ok(())
}

pub(crate) fn write_toplevels_json(
    toplevels: &[ToplevelInfo],
    out: &mut impl Write,
) -> Result<(), AppError> {
    let json = serde_json::to_string_pretty(toplevels)?;
    writeln!(out, "{json}").map_err(map_io)?;
    out.flush().map_err(map_io)?;
    Ok(())
}

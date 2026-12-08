//! Interactive region and point selection via `libwaysip` (the `selector` feature).

use libwayshot::{
    LogicalRegion, Result as WayshotResult, WayshotConnection,
    region::{Position, Region, Size},
};

#[cfg(test)]
mod tests;

/// Converts `libwaysip` size/position into a `libwayshot` [`LogicalRegion`].
pub(crate) fn waysip_to_region(
    size: libwaysip::Size,
    position: libwaysip::Position,
) -> WayshotResult<LogicalRegion> {
    let size = Size {
        width: size.width.try_into().map_err(|_| {
            libwayshot::Error::FreezeCallbackError("width cannot be negative".to_string())
        })?,
        height: size.height.try_into().map_err(|_| {
            libwayshot::Error::FreezeCallbackError("height cannot be negative".to_string())
        })?,
    };
    Ok(LogicalRegion {
        inner: Region {
            position: Position {
                x: position.x,
                y: position.y,
            },
            size,
        },
    })
}

fn color_from_hex(rgba_hex: String) -> Result<libwaysip::Color, String> {
    libwaysip::Color::hex_to_color(rgba_hex.clone())
        .map_err(|e| format!("Failed to parse color \"{rgba_hex}\" as rgba hex: {e}"))
}

/// Runs WaySip area selection and returns the chosen region. Used for both freeze and live paths.
pub(crate) fn get_region_area(
    conn: &WayshotConnection,
    foreground_color: Option<String>,
    background_color: Option<String>,
) -> Result<LogicalRegion, String> {
    let mut info = libwaysip::WaySip::new();
    if let Some(color) = foreground_color {
        info = info.with_border_text_color(color_from_hex(color)?);
    }
    if let Some(color) = background_color {
        info = info.with_background_color(color_from_hex(color)?);
    }
    let info = info
        .with_connection(conn.conn.clone())
        .with_selection_type(libwaysip::SelectionType::Area)
        .get()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "No area selected".to_string())?;
    waysip_to_region(info.size(), info.left_top_point()).map_err(|e| e.to_string())
}

/// Runs WaySip point selection and returns a 1×1 region. Used for both freeze and live paths.
#[cfg(feature = "color_picker")]
pub(crate) fn get_region_point(conn: &WayshotConnection) -> Result<LogicalRegion, String> {
    let info = libwaysip::WaySip::new()
        .with_connection(conn.conn.clone())
        .with_selection_type(libwaysip::SelectionType::Point)
        .get()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Failed to capture the point".to_string())?;
    waysip_to_region(
        libwaysip::Size {
            width: 1,
            height: 1,
        },
        info.left_top_point(),
    )
    .map_err(|e| e.to_string())
}

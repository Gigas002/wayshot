//! The [`PixelSource`] over `waycapture-wayland`.

use waycapture_core::{ColorFormat, LogicalRegion, Position, Region, Size};
use waycapture_wayland::WayshotConnection;
use waypicker_core::{Color, PixelSource};

use crate::Error;

#[cfg(test)]
mod tests;

/// Reads pixels from the compositor of `WAYLAND_DISPLAY` over `ext-image-copy-capture`.
#[derive(Debug)]
pub struct WaylandSource {
    conn: WayshotConnection,
}

impl WaylandSource {
    /// Connects to the compositor and lists its outputs.
    pub fn connect() -> Result<Self, Error> {
        Ok(Self {
            conn: WayshotConnection::new()?,
        })
    }

    /// Reads over an existing connection (a test compositor's, for one).
    pub fn new(conn: WayshotConnection) -> Self {
        Self { conn }
    }
}

/// The first pixel of `data`, laid out as `color`.
pub(crate) fn first_pixel(color: ColorFormat, data: &[u8]) -> Option<Color> {
    match color {
        ColorFormat::Rgb8 => match data {
            [r, g, b, ..] => Some(Color::from([*r, *g, *b, 255])),
            _ => None,
        },
        ColorFormat::Rgba8 => match data {
            [r, g, b, a, ..] => Some(Color::from([*r, *g, *b, *a])),
            _ => None,
        },
    }
}

impl PixelSource for WaylandSource {
    type Error = Error;

    /// Captures the logical pixel at `point`; on a scaled output it covers several physical
    /// pixels, and the top-left one is read.
    fn pixel(&mut self, point: Position) -> Result<Color, Error> {
        let region = LogicalRegion {
            inner: Region {
                position: point,
                size: Size {
                    width: 1,
                    height: 1,
                },
            },
        };
        let shot = self.conn.screenshot(region, false).map_err(|e| match e {
            waycapture_wayland::Error::RegionOnNoOutput(_) => Error::NoOutputAt(point),
            e => e.into(),
        })?;
        let frame = shot.frames.into_iter().next().ok_or(Error::Empty(point))?;
        let pixels = frame
            .into_pixels()
            .map_err(waycapture_wayland::Error::from)?;
        first_pixel(pixels.color, &pixels.data).ok_or(Error::Empty(point))
    }
}

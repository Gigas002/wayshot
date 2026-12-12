//! The [`PixelSource`] over KWin's ScreenShot2 (`waycapture-kwin`), on KDE.

use waycapture_core::{LogicalRegion, Position, Region, Size};
use waycapture_kwin::{KWin, Target};
use waypicker_core::{Color, PixelSource};

use crate::Error;
use crate::wayland::first_pixel;

/// Reads pixels through KWin.
#[derive(Debug)]
pub struct KWinSource {
    kwin: KWin,
}

impl KWinSource {
    /// KWin on the session bus.
    ///
    /// # Errors
    ///
    /// Without a session bus.
    pub fn connect() -> Result<Self, Error> {
        Ok(Self::new(KWin::connect()?))
    }

    /// Reads through `kwin` (a test KWin's, for one).
    pub fn new(kwin: KWin) -> Self {
        Self { kwin }
    }
}

impl PixelSource for KWinSource {
    type Error = Error;

    /// The logical pixel at `point`, at the output's resolution: the top-left physical
    /// pixel of it.
    fn pixel(&mut self, point: Position) -> Result<Color, Error> {
        let region = Region {
            position: point,
            size: Size {
                width: 1,
                height: 1,
            },
        };
        let pixels = self
            .kwin
            .capture(&Target::Area(region), false)?
            .into_frame(LogicalRegion { inner: region })
            .into_pixels()
            .map_err(waycapture_wayland::Error::from)?;
        first_pixel(pixels.color, &pixels.data).ok_or(Error::Empty(point))
    }
}

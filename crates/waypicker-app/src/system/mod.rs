//! The [`PixelSource`] of the running desktop: Wayland's capture protocols where the
//! compositor has them, else (with `kwin`) KWin's ScreenShot2.

use waycapture_core::Position;
use waypicker_core::{Color, PixelSource};

#[cfg(feature = "kwin")]
use crate::KWinSource;
use crate::{Error, WaylandSource};

/// The source [`SystemSource::connect`] found.
#[derive(Debug)]
pub enum SystemSource {
    /// ext-image-copy-capture (boxed: the larger by far).
    Wayland(Box<WaylandSource>),
    /// KWin's ScreenShot2.
    #[cfg(feature = "kwin")]
    KWin(KWinSource),
}

impl SystemSource {
    /// Wayland capture; when the compositor lacks it, KWin's (with `kwin`).
    ///
    /// # Errors
    ///
    /// The Wayland error when neither works.
    pub fn connect() -> Result<Self, Error> {
        match WaylandSource::connect() {
            Ok(source) => Ok(Self::Wayland(Box::new(source))),
            #[cfg(feature = "kwin")]
            Err(Error::Capture(waycapture_wayland::Error::ProtocolNotFound(_)))
                if let Ok(kwin) = KWinSource::connect() =>
            {
                Ok(Self::KWin(kwin))
            }
            Err(e) => Err(e),
        }
    }
}

impl PixelSource for SystemSource {
    type Error = Error;

    fn pixel(&mut self, point: Position) -> Result<Color, Error> {
        match self {
            Self::Wayland(source) => source.pixel(point),
            #[cfg(feature = "kwin")]
            Self::KWin(source) => source.pixel(point),
        }
    }
}

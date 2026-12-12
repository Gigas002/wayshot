//! The [`Backend`] of the running desktop: Wayland's capture protocols where the
//! compositor has them, else (with `kwin`) KWin's ScreenShot2.

use image::DynamicImage;
use waycapture_core::OutputInfo;
use wayshot_core::{Backend, Target, Toplevel};

#[cfg(feature = "kwin")]
use crate::KWinBackend;
use crate::{Error, WaylandBackend};

/// The backend [`SystemBackend::connect`] found.
#[derive(Debug)]
pub enum SystemBackend {
    /// ext-image-copy-capture (boxed: the larger by far).
    Wayland(Box<WaylandBackend>),
    /// KWin's ScreenShot2.
    #[cfg(feature = "kwin")]
    KWin(KWinBackend),
}

impl SystemBackend {
    /// Wayland capture; when the compositor lacks it, KWin's (with `kwin`).
    ///
    /// # Errors
    ///
    /// The Wayland error when neither works.
    pub fn connect() -> Result<Self, Error> {
        match WaylandBackend::connect() {
            Ok(backend) => Ok(Self::Wayland(Box::new(backend))),
            #[cfg(feature = "kwin")]
            Err(Error::Wayland(waycapture_wayland::Error::ProtocolNotFound(_)))
                if let Ok(kwin) = KWinBackend::connect() =>
            {
                Ok(Self::KWin(kwin))
            }
            Err(e) => Err(e),
        }
    }
}

impl Backend for SystemBackend {
    type Error = Error;

    fn outputs(&self) -> Vec<OutputInfo> {
        match self {
            Self::Wayland(b) => b.outputs(),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.outputs(),
        }
    }

    fn toplevels(&self) -> Vec<Toplevel> {
        match self {
            Self::Wayland(b) => b.toplevels(),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.toplevels(),
        }
    }

    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error> {
        match self {
            Self::Wayland(b) => b.capture(target, cursor),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.capture(target, cursor),
        }
    }
}

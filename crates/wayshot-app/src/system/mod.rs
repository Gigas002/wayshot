//! The [`Backend`] of the running desktop: Wayland's capture protocols where the
//! compositor has them, else (with `kwin`) KWin's ScreenShot2; for listing outputs only,
//! the plain output list where neither captures.

use image::DynamicImage;
use waycapture_core::OutputInfo;
use wayshot_core::{Backend, Target, Toplevel};

#[cfg(feature = "kwin")]
use crate::KWinBackend;
use crate::{Error, WaylandBackend};

#[cfg(test)]
mod tests;

/// The backend [`SystemBackend::connect`] found.
#[derive(Debug)]
pub enum SystemBackend {
    /// ext-image-copy-capture (boxed: the larger by far).
    Wayland(Box<WaylandBackend>),
    /// KWin's ScreenShot2.
    #[cfg(feature = "kwin")]
    KWin(KWinBackend),
    /// No capture, only the outputs ([`SystemBackend::connect_for_outputs`]): capturing
    /// fails with the protocol the compositor lacks, and no windows are listed.
    OutputsOnly {
        /// The compositor's outputs.
        outputs: Vec<OutputInfo>,
        /// The capture protocol it lacks.
        missing: String,
    },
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

    /// For listing outputs: [`SystemBackend::connect`], or where no capture protocol is
    /// there, [`SystemBackend::OutputsOnly`] with the compositor's outputs.
    ///
    /// # Errors
    ///
    /// [`SystemBackend::connect`]'s, when the outputs can't be listed either.
    pub fn connect_for_outputs() -> Result<Self, Error> {
        match Self::connect() {
            Err(Error::Wayland(waycapture_wayland::Error::ProtocolNotFound(missing))) => {
                match list_outputs() {
                    Ok(outputs) => Ok(Self::OutputsOnly { outputs, missing }),
                    Err(_) => Err(waycapture_wayland::Error::ProtocolNotFound(missing).into()),
                }
            }
            other => other,
        }
    }
}

/// The outputs of the compositor of `WAYLAND_DISPLAY`, without capture.
fn list_outputs() -> Result<Vec<OutputInfo>, Error> {
    let conn = waycapture_wayland::connect(None).map_err(waycapture_wayland::Error::from)?;
    Ok(waycapture_wayland::list_outputs(&conn)?
        .into_iter()
        .map(|output| output.info)
        .collect())
}

impl Backend for SystemBackend {
    type Error = Error;

    fn outputs(&self) -> Vec<OutputInfo> {
        match self {
            Self::Wayland(b) => b.outputs(),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.outputs(),
            Self::OutputsOnly { outputs, .. } => outputs.clone(),
        }
    }

    fn toplevels(&self) -> Vec<Toplevel> {
        match self {
            Self::Wayland(b) => b.toplevels(),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.toplevels(),
            Self::OutputsOnly { .. } => Vec::new(),
        }
    }

    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error> {
        match self {
            Self::Wayland(b) => b.capture(target, cursor),
            #[cfg(feature = "kwin")]
            Self::KWin(b) => b.capture(target, cursor),
            Self::OutputsOnly { missing, .. } => {
                Err(waycapture_wayland::Error::ProtocolNotFound(missing.clone()).into())
            }
        }
    }
}

//! The [`Backend`] over KWin's ScreenShot2 (`waycapture-kwin`), on KDE, where the
//! compositor has no ext-image-copy-capture.

use image::DynamicImage;
use waycapture_core::{EmbeddedRegion, LogicalRegion, OutputInfo};
use waycapture_kwin::KWin;

use wayshot_core::{Backend, Target, Toplevel};

use crate::Error;

#[cfg(test)]
mod tests;

/// Captures through KWin, the outputs listed over Wayland.
#[derive(Debug)]
pub struct KWinBackend {
    kwin: KWin,
    outputs: Vec<OutputInfo>,
}

impl KWinBackend {
    /// KWin on the session bus, the outputs from the compositor of `WAYLAND_DISPLAY`.
    ///
    /// # Errors
    ///
    /// When either can't be reached.
    pub fn connect() -> Result<Self, Error> {
        let conn = waycapture_wayland::connect(None).map_err(waycapture_wayland::Error::from)?;
        Ok(Self::new(
            KWin::connect()?,
            waycapture_wayland::list_outputs(&conn)?
                .into_iter()
                .map(|output| output.info)
                .collect(),
        ))
    }

    /// Captures through `kwin`, with these outputs (a test KWin's, for one).
    pub fn new(kwin: KWin, outputs: Vec<OutputInfo>) -> Self {
        Self { kwin, outputs }
    }

    fn shot(
        &self,
        target: &waycapture_kwin::Target,
        region: LogicalRegion,
        cursor: bool,
    ) -> Result<DynamicImage, Error> {
        let frame = self.kwin.capture(target, cursor)?.into_frame(region);
        frame
            .into_image()
            .map_err(|e| waycapture_wayland::Error::from(e).into())
    }
}

/// The part of the layout every output covers.
fn bounds(outputs: &[OutputInfo]) -> Result<LogicalRegion, Error> {
    let regions: Vec<_> = outputs.iter().map(|o| o.logical_region).collect();
    waycapture_core::bounding_box(&regions).map_err(|e| waycapture_wayland::Error::from(e).into())
}

/// `region` clipped to the outputs' bounding box, as the Wayland path does: KWin would
/// return what lies beyond every output as transparent pixels (and allocate a mistyped
/// `60000x60000`). A region that touches no output fails as it does there.
fn clip(region: LogicalRegion, outputs: &[OutputInfo]) -> Result<LogicalRegion, Error> {
    let on_no_output = || Error::from(waycapture_wayland::Error::RegionOnNoOutput(region));
    let clipped = EmbeddedRegion::new(region, bounds(outputs)?)
        .ok_or_else(on_no_output)?
        .logical();
    if outputs
        .iter()
        .any(|output| EmbeddedRegion::new(clipped, output.logical_region).is_some())
    {
        Ok(clipped)
    } else {
        Err(on_no_output())
    }
}

impl Backend for KWinBackend {
    type Error = Error;

    fn outputs(&self) -> Vec<OutputInfo> {
        self.outputs.clone()
    }

    /// None: KWin lists no windows to other programs (no ext-foreign-toplevel-list).
    fn toplevels(&self) -> Vec<Toplevel> {
        Vec::new()
    }

    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error> {
        use waycapture_kwin::Target as KWinTarget;
        match target {
            Target::Region(region) => {
                let region = clip(*region, &self.outputs)?;
                self.shot(&KWinTarget::Area(region.inner), region, cursor)
            }
            Target::Output(name) => {
                let output = self
                    .outputs
                    .iter()
                    .find(|output| output.name == *name)
                    .ok_or_else(|| Error::NotFound(format!("No output named '{name}' found")))?;
                self.shot(
                    &KWinTarget::Screen(name.clone()),
                    output.logical_region,
                    cursor,
                )
            }
            // KWin's window handle (its internal id).
            Target::Toplevel(handle) => self.shot(
                &KWinTarget::Window(handle.clone()),
                LogicalRegion::default(),
                cursor,
            ),
            Target::All => self.shot(&KWinTarget::Workspace, bounds(&self.outputs)?, cursor),
        }
    }
}

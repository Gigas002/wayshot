//! The [`Backend`] over `waycapture-wayland`.

use image::DynamicImage;
use waycapture_core::{Frame, OutputInfo, compose::compose};
use waycapture_wayland::{FrameMemory, Shot, WayshotConnection};

use wayshot_core::{Backend, Target, Toplevel};

use crate::Error;

/// Captures from the compositor of `WAYLAND_DISPLAY` over `ext-image-copy-capture`.
#[derive(Debug)]
pub struct WaylandBackend {
    conn: WayshotConnection,
}

impl WaylandBackend {
    /// Connects to the compositor and lists its outputs and windows.
    pub fn connect() -> Result<Self, Error> {
        Ok(Self {
            conn: WayshotConnection::new()?,
        })
    }

    /// Captures over an existing connection (a test compositor's, for one).
    pub fn new(conn: WayshotConnection) -> Self {
        Self { conn }
    }
}

/// A region's frames as one image.
fn shot_image(shot: Shot) -> Result<DynamicImage, Error> {
    compose(shot.frames, shot.region, shot.max_scale)
        .map_err(|e| waycapture_wayland::Error::from(e).into())
}

/// One output's or window's frame as an image.
fn frame_image(frame: Frame<FrameMemory>) -> Result<DynamicImage, Error> {
    frame
        .into_image()
        .map_err(|e| waycapture_wayland::Error::from(e).into())
}

impl Backend for WaylandBackend {
    type Error = Error;

    fn outputs(&self) -> Vec<OutputInfo> {
        self.conn
            .get_all_outputs()
            .iter()
            .map(|output| output.info.clone())
            .collect()
    }

    fn toplevels(&self) -> Vec<Toplevel> {
        self.conn
            .get_all_toplevels()
            .iter()
            .filter(|toplevel| toplevel.active)
            .map(|toplevel| Toplevel {
                title: toplevel.title.clone(),
                app_id: toplevel.app_id.clone(),
                identifier: toplevel.identifier.clone(),
            })
            .collect()
    }

    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Error> {
        match target {
            Target::Region(region) => shot_image(self.conn.screenshot(*region, cursor)?),
            Target::Output(name) => {
                let output = self
                    .conn
                    .get_all_outputs()
                    .iter()
                    .find(|output| output.info.name == *name)
                    .ok_or_else(|| Error::NotFound(format!("No output named '{name}' found")))?;
                frame_image(self.conn.screenshot_single_output(output, cursor)?)
            }
            Target::Toplevel(identifier) => {
                let toplevel = self
                    .conn
                    .get_all_toplevels()
                    .iter()
                    .filter(|toplevel| toplevel.active)
                    .find(|toplevel| toplevel.identifier == *identifier)
                    .ok_or_else(|| {
                        Error::NotFound(format!("No toplevel window matched '{identifier}'"))
                    })?;
                frame_image(self.conn.screenshot_toplevel(toplevel, cursor)?)
            }
            Target::All => shot_image(self.conn.screenshot_all(cursor)?),
        }
    }
}

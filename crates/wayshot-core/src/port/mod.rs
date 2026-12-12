//! The port to the compositor, implemented by `wayshot-app`'s `WaylandBackend` and by
//! fakes in tests.

use image::DynamicImage;
use waycapture_core::{LogicalRegion, OutputInfo};

/// What to capture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A region of the layout, across every output it touches.
    Region(LogicalRegion),
    /// The output with this name.
    Output(String),
    /// The open window with this identifier.
    Toplevel(String),
    /// Every output.
    All,
}

/// An open window that can be captured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toplevel {
    /// Window title.
    pub title: String,
    /// Application ID.
    pub app_id: String,
    /// The compositor's identifier, what [`Target::Toplevel`] names.
    pub identifier: String,
}

/// The compositor, as the use case sees it.
pub trait Backend {
    /// Why a capture failed.
    type Error;

    /// The outputs, in the compositor's order.
    fn outputs(&self) -> Vec<OutputInfo>;
    /// The open windows.
    fn toplevels(&self) -> Vec<Toplevel>;
    /// `target` as one image.
    fn capture(&mut self, target: &Target, cursor: bool) -> Result<DynamicImage, Self::Error>;
}

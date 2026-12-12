//! Regions, toplevel handles, and capture target helpers.
//!
//! Geometry primitives ([`Position`], [`Size`], [`Region`], [`LogicalRegion`],
//! [`EmbeddedRegion`]) come from [`waycapture_core`].

pub use waycapture_core::{EmbeddedRegion, LogicalRegion, Position, Region, Size};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;

use crate::{
    WayshotConnection,
    error::{Error, Result},
    output::OutputInfo,
};

#[cfg(all(test, unix))]
mod tests;

/// Callback invoked while outputs are frozen on layer-shell overlays to choose a region.
pub type FreezeCallback = Box<dyn Fn(&WayshotConnection) -> Result<LogicalRegion>>;

/// Ways to specify which region or outputs a screenshot should capture.
pub enum RegionCapturer {
    /// Capture all of the given outputs.
    Outputs(Vec<OutputInfo>),
    /// Capture an already known [`LogicalRegion`].
    Region(LogicalRegion),
    /// Freeze all outputs on overlay surfaces and run the callback to select a region.
    Freeze(FreezeCallback),
}

/// Metadata and handle for a Wayland foreign toplevel (window).
#[derive(Debug, Clone)]
pub struct TopLevel {
    /// Underlying Wayland foreign toplevel handle.
    pub handle: ExtForeignToplevelHandleV1,
    /// Window title.
    pub title: String,
    /// Application ID (e.g. `"Alacritty"`).
    pub app_id: String,
    /// Compositor-assigned unique identifier.
    pub identifier: String,
    /// Whether the toplevel was open when listed: always `true` for toplevels from
    /// [`crate::WayshotConnection::get_all_toplevels`]. Once the window closes, its `handle`
    /// is destroyed (`handle.is_alive()` is `false`) and the next refresh drops it.
    pub active: bool,
}

/// Accessor trait for types that reference an [`ExtForeignToplevelHandleV1`].
pub trait AsExtForeignToplevel {
    /// Returns the underlying foreign toplevel handle.
    fn toplevel(&self) -> &ExtForeignToplevelHandleV1;
}

impl AsExtForeignToplevel for TopLevel {
    fn toplevel(&self) -> &ExtForeignToplevelHandleV1 {
        &self.handle
    }
}

impl AsExtForeignToplevel for &TopLevel {
    fn toplevel(&self) -> &ExtForeignToplevelHandleV1 {
        &self.handle
    }
}

impl AsExtForeignToplevel for ExtForeignToplevelHandleV1 {
    fn toplevel(&self) -> &ExtForeignToplevelHandleV1 {
        self
    }
}

impl AsExtForeignToplevel for &ExtForeignToplevelHandleV1 {
    fn toplevel(&self) -> &ExtForeignToplevelHandleV1 {
        self
    }
}

impl AsRef<ExtForeignToplevelHandleV1> for TopLevel {
    fn as_ref(&self) -> &ExtForeignToplevelHandleV1 {
        &self.handle
    }
}

impl TopLevel {
    /// Creates a new active [`TopLevel`] with empty metadata fields.
    pub fn new(handle: ExtForeignToplevelHandleV1) -> Self {
        Self {
            handle,
            title: String::new(),
            app_id: String::new(),
            identifier: String::new(),
            active: true,
        }
    }

    /// Formats `"<app_id> <title>"`.
    pub fn id_and_title(&self) -> String {
        format!("{} {}", self.app_id, self.title)
    }

    /// Formats `"app_id: \"...\", title: \"...\", identifier: \"...\""`.
    pub fn id_title_identifier(&self) -> String {
        format!(
            "app_id: \"{}\", title: \"{}\", identifier: \"{}\"",
            self.app_id, self.title, self.identifier
        )
    }
}

impl From<&OutputInfo> for LogicalRegion {
    fn from(output_info: &OutputInfo) -> Self {
        output_info.logical_region
    }
}

/// Computes the bounding [`LogicalRegion`] covering all `outputs`.
pub fn outputs_bounding_box(outputs: &[OutputInfo]) -> Result<LogicalRegion> {
    let regions: Vec<LogicalRegion> = outputs.iter().map(|o| o.logical_region).collect();
    waycapture_core::bounding_box(&regions).map_err(Error::from)
}

/// Returns the outputs that `region` touches, paired with the intersected [`EmbeddedRegion`].
pub(crate) fn outputs_for_region(
    outputs: &[OutputInfo],
    region: LogicalRegion,
) -> Vec<(OutputInfo, Option<EmbeddedRegion>)> {
    outputs
        .iter()
        .filter_map(|output| {
            EmbeddedRegion::new(region, output.logical_region)
                .map(|embedded| (output.clone(), Some(embedded)))
        })
        .collect()
}

pub(crate) use waycapture_core::physical_crop;

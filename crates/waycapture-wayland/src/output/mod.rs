//! Wayland output metadata and transform conversion.

use std::fmt::Display;

use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
};
use waycapture_core::{LogicalRegion, Position, Region, Size, Transform};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{wl_output, wl_output::WlOutput},
};

#[cfg(all(test, unix))]
mod tests;

/// Converts a Wayland `wl_output::Transform` to [`waycapture_core::Transform`].
pub(crate) fn wl_transform_to_core(transform: wl_output::Transform) -> Transform {
    match transform {
        wl_output::Transform::Normal => Transform::Normal,
        wl_output::Transform::_90 => Transform::Rotate90,
        wl_output::Transform::_180 => Transform::Rotate180,
        wl_output::Transform::_270 => Transform::Rotate270,
        wl_output::Transform::Flipped => Transform::Flipped,
        wl_output::Transform::Flipped90 => Transform::Flipped90,
        wl_output::Transform::Flipped180 => Transform::Flipped180,
        wl_output::Transform::Flipped270 => Transform::Flipped270,
        _ => Transform::Normal,
    }
}

/// The outputs of a connection, kept up to date by smithay-client-toolkit: outputs plugged
/// in or out show up at the next dispatch of its queue.
pub(crate) struct OutputsState {
    registry: RegistryState,
    pub(crate) outputs: OutputState,
}

impl OutputsState {
    pub(crate) fn new(
        globals: &wayland_client::globals::GlobalList,
        qh: &QueueHandle<Self>,
    ) -> Self {
        Self {
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
        }
    }

    /// Every output the compositor described completely (with a name, wl_output v4).
    pub(crate) fn infos(&self) -> Vec<OutputInfo> {
        self.outputs
            .outputs()
            .filter_map(|wl_output| {
                let Some(info) = self.outputs.info(&wl_output) else {
                    tracing::debug!("skipping an output the compositor has not described yet");
                    return None;
                };
                let mode = info.modes.iter().find(|mode| mode.current);
                let built = from_parts(
                    wl_output,
                    info.name.clone(),
                    info.description.clone(),
                    info.transform,
                    mode.map(|mode| mode.dimensions),
                    info.logical_position,
                    info.logical_size,
                );
                if built.is_none() {
                    tracing::error!("Ignoring a wl_output with version < 4.");
                }
                built
            })
            .collect()
    }
}

/// Builds an [`OutputInfo`] from what the compositor sent; `None` without a name (an
/// output below wl_output v4).
pub(crate) fn from_parts(
    wl_output: WlOutput,
    name: Option<String>,
    description: Option<String>,
    transform: wl_output::Transform,
    mode: Option<(i32, i32)>,
    logical_position: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
) -> Option<OutputInfo> {
    let size = |(width, height): (i32, i32)| Size {
        width: width.max(0) as u32,
        height: height.max(0) as u32,
    };
    let (x, y) = logical_position.unwrap_or_default();
    Some(OutputInfo {
        wl_output,
        name: name?,
        description: description.unwrap_or_default(),
        transform,
        physical_size: mode.map(size).unwrap_or_default(),
        logical_region: LogicalRegion {
            inner: Region {
                position: Position { x, y },
                size: logical_size.map(size).unwrap_or_default(),
            },
        },
    })
}

impl OutputHandler for OutputsState {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        tracing::debug!("output added: {output:?}");
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        tracing::debug!("output removed: {output:?}");
    }
}

impl ProvidesRegistryState for OutputsState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers!(OutputState);
}

delegate_registry!(OutputsState);
delegate_dispatch2!(OutputsState);

/// Represents an accessible Wayland output.
///
/// Do not instantiate directly; obtain instances from [`crate::WayshotConnection::get_all_outputs`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OutputInfo {
    /// Underlying Wayland `wl_output` proxy.
    pub wl_output: WlOutput,
    /// Connector name (e.g. `"DP-1"`).
    pub name: String,
    /// Human-readable output description from the compositor.
    pub description: String,
    /// Active output transform (rotation / flip).
    pub transform: wl_output::Transform,
    /// Unrotated physical mode size in pixels.
    pub physical_size: Size,
    /// Logical position and size in the compositor layout.
    pub logical_region: LogicalRegion,
}

/// Lightweight output descriptor carrying only a [`WlOutput`] and [`wl_output::Transform`]
/// for [`crate::WayshotConnection::screenshot_single_output`].
pub struct SingleOutputInfo {
    wl_output: WlOutput,
    transform: wl_output::Transform,
}

impl SingleOutputInfo {
    /// Creates a new [`SingleOutputInfo`] with [`wl_output::Transform::Normal`].
    pub fn new(wl_output: WlOutput) -> Self {
        Self {
            wl_output,
            transform: wl_output::Transform::Normal,
        }
    }

    /// Sets the [`wl_output::Transform`] on this output descriptor.
    pub fn transform(mut self, transform: wl_output::Transform) -> Self {
        self.transform = transform;
        self
    }

    /// Returns a cloned handle to the underlying [`WlOutput`].
    pub fn wl_output(&self) -> WlOutput {
        self.wl_output.clone()
    }
}

impl AsRef<WlOutput> for OutputInfo {
    fn as_ref(&self) -> &WlOutput {
        &self.wl_output
    }
}

/// Conversion into an [`OutputInfo`] for single-output capture helpers.
pub trait ToOutputInfo {
    /// Converts `self` into an [`OutputInfo`].
    fn output_info(self) -> OutputInfo;
}

impl ToOutputInfo for WlOutput {
    fn output_info(self) -> OutputInfo {
        OutputInfo {
            wl_output: self,
            name: String::new(),
            description: String::new(),
            transform: wl_output::Transform::Normal,
            physical_size: Size::default(),
            logical_region: LogicalRegion::default(),
        }
    }
}

impl ToOutputInfo for &WlOutput {
    fn output_info(self) -> OutputInfo {
        self.clone().output_info()
    }
}

impl ToOutputInfo for &SingleOutputInfo {
    fn output_info(self) -> OutputInfo {
        OutputInfo {
            wl_output: self.wl_output.clone(),
            name: String::new(),
            description: String::new(),
            transform: self.transform,
            physical_size: Size::default(),
            logical_region: LogicalRegion::default(),
        }
    }
}

impl ToOutputInfo for &OutputInfo {
    fn output_info(self) -> OutputInfo {
        self.clone()
    }
}

impl ToOutputInfo for OutputInfo {
    fn output_info(self) -> OutputInfo {
        self
    }
}

impl Display for OutputInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{name} ({description})",
            name = self.name,
            description = self.description
        )
    }
}

impl OutputInfo {
    /// Physical pixels per logical pixel, accounting for 90°/270° transforms.
    pub(crate) fn scale(&self) -> f64 {
        wl_transform_to_core(self.transform)
            .output_scale(self.physical_size, self.logical_region.inner.size)
    }

    /// Returns the unrotated physical mode size.
    pub fn physical_size(&self) -> Size {
        self.physical_size
    }

    /// Returns the logical size in compositor layout coordinates.
    pub fn logical_size(&self) -> Size {
        self.logical_region.inner.size
    }

    /// Returns the logical top-left position in compositor layout coordinates.
    pub fn logical_position(&self) -> Position {
        self.logical_region.inner.position
    }
}

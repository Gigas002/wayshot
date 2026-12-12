//! Outputs: each `wl_output` with its description ([`OutputInfo`], from
//! `waycapture-core`), and transform conversion.

use std::fmt::Display;

use waycapture_core::{LogicalRegion, OutputInfo, Position, Region, Size, Transform};
use wayland_client::protocol::{wl_output, wl_output::WlOutput};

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

/// Converts a [`waycapture_core::Transform`] back to a Wayland `wl_output::Transform`.
#[cfg(any(test, feature = "capture"))]
pub fn core_transform_to_wl(transform: Transform) -> wl_output::Transform {
    match transform {
        Transform::Normal => wl_output::Transform::Normal,
        Transform::Rotate90 => wl_output::Transform::_90,
        Transform::Rotate180 => wl_output::Transform::_180,
        Transform::Rotate270 => wl_output::Transform::_270,
        Transform::Flipped => wl_output::Transform::Flipped,
        Transform::Flipped90 => wl_output::Transform::Flipped90,
        Transform::Flipped180 => wl_output::Transform::Flipped180,
        Transform::Flipped270 => wl_output::Transform::Flipped270,
    }
}

/// An output's description from what the compositor sent. What wasn't sent defaults to
/// zero sizes, the layout's origin, an empty name and description (an output below
/// `wl_output` v4 has neither) and scale 1.
pub fn info_from_parts(
    name: Option<String>,
    description: Option<String>,
    transform: wl_output::Transform,
    scale: i32,
    mode: Option<(i32, i32)>,
    logical_position: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
) -> OutputInfo {
    let size = |(width, height): (i32, i32)| Size {
        width: width.max(0) as u32,
        height: height.max(0) as u32,
    };
    let (x, y) = logical_position.unwrap_or_default();
    OutputInfo {
        name: name.unwrap_or_default(),
        description: description.unwrap_or_default(),
        transform: wl_transform_to_core(transform),
        scale: scale.max(1),
        physical_size: mode.map(size).unwrap_or_default(),
        logical_region: LogicalRegion {
            inner: Region {
                position: Position { x, y },
                size: logical_size.map(size).unwrap_or_default(),
            },
        },
    }
}

/// An output's description from smithay-client-toolkit's: see [`info_from_parts`].
pub fn info(info: &smithay_client_toolkit::output::OutputInfo) -> OutputInfo {
    let mode = info.modes.iter().find(|mode| mode.current);
    info_from_parts(
        info.name.clone(),
        info.description.clone(),
        info.transform,
        info.scale_factor,
        mode.map(|mode| mode.dimensions),
        info.logical_position,
        info.logical_size,
    )
}

/// An output the compositor announced: its `wl_output` and its description.
///
/// Obtain them from [`crate::list_outputs`], or `WayshotConnection::get_all_outputs`
/// with `capture`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Output {
    /// The `wl_output` proxy.
    pub wl_output: WlOutput,
    /// What the compositor said about it.
    pub info: OutputInfo,
}

/// Lightweight output descriptor carrying only a [`WlOutput`] and [`wl_output::Transform`]
/// for `WayshotConnection::screenshot_single_output` (`capture`).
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

impl AsRef<WlOutput> for Output {
    fn as_ref(&self) -> &WlOutput {
        &self.wl_output
    }
}

/// Conversion into an [`Output`] for single-output capture helpers; what isn't known
/// takes [`OutputInfo`]'s defaults.
pub trait ToOutput {
    /// Converts `self` into an [`Output`].
    fn output(self) -> Output;
}

impl ToOutput for WlOutput {
    fn output(self) -> Output {
        Output {
            wl_output: self,
            info: OutputInfo {
                scale: 1,
                ..OutputInfo::default()
            },
        }
    }
}

impl ToOutput for &WlOutput {
    fn output(self) -> Output {
        self.clone().output()
    }
}

impl ToOutput for &SingleOutputInfo {
    fn output(self) -> Output {
        let mut output = self.wl_output.clone().output();
        output.info.transform = wl_transform_to_core(self.transform);
        output
    }
}

impl ToOutput for &Output {
    fn output(self) -> Output {
        self.clone()
    }
}

impl ToOutput for Output {
    fn output(self) -> Output {
        self
    }
}

impl Display for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.info.fmt(f)
    }
}

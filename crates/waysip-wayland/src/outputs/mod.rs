//! Outputs: each `wl_output` the compositor announces, with its xdg-output (where it is
//! in the layout and how big, in logical pixels), kept by smithay-client-toolkit.

use smithay_client_toolkit::output::{OutputHandler, OutputState};
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};
use waysip_core::{Position, ScreenInfo, Size};

use crate::connection::{Raw, State};

#[cfg(test)]
mod tests;

/// An output as the overlay sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct OutputInfo {
    /// Its name and description (`wl_output`), place and logical size (xdg-output) and its
    /// mode's size.
    pub screen: ScreenInfo,
    /// Its integer scale: buffers have `scale` pixels per logical pixel.
    pub scale: i32,
}

/// An output the overlay announced, in announcement order: its index is its surface's.
#[derive(Debug)]
pub(crate) struct Output {
    pub wl: wl_output::WlOutput,
    /// What it was last described as; kept when it is unplugged, so indices stay put.
    pub info: OutputInfo,
    pub has_surface: bool,
}

/// What the overlay needs of an output, once xdg-output has given it a usable logical
/// size: `None` before.
pub(crate) fn from_parts(
    name: Option<String>,
    description: Option<String>,
    mode: Option<(i32, i32)>,
    scale: i32,
    logical_position: Option<(i32, i32)>,
    logical_size: Option<(i32, i32)>,
) -> Option<OutputInfo> {
    let (width, height) = logical_size.filter(|&(w, h)| w > 0 && h > 0)?;
    let (x, y) = logical_position.unwrap_or_default();
    let (mode_width, mode_height) = mode.unwrap_or_default();
    Some(OutputInfo {
        screen: ScreenInfo {
            position: Position { x, y },
            screen_size: Size { width, height },
            output_size: Size {
                width: mode_width,
                height: mode_height,
            },
            name: name.unwrap_or_default(),
            description: description.unwrap_or_default(),
        },
        scale: scale.max(1),
    })
}

impl State {
    /// `wl`'s description, once it is complete.
    fn describe(&self, wl: &wl_output::WlOutput) -> Option<OutputInfo> {
        let info = self.output_state.info(wl)?;
        let mode = info.modes.iter().find(|mode| mode.current);
        from_parts(
            info.name,
            info.description,
            mode.map(|mode| mode.dimensions),
            info.scale_factor,
            info.logical_position,
            info.logical_size,
        )
    }

    /// Records `wl`'s description; a complete one announces a new output.
    fn described(&mut self, wl: wl_output::WlOutput) {
        let Some(info) = self.describe(&wl) else {
            return;
        };
        match self.outputs.iter_mut().find(|o| o.wl == wl) {
            Some(output) => output.info = info,
            None => {
                self.outputs.push(Output {
                    wl,
                    info,
                    has_surface: false,
                });
                self.raw.push_back(Raw::OutputReady(self.outputs.len() - 1));
            }
        }
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: wl_output::WlOutput) {
        self.described(output);
    }

    fn update_output(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.described(output);
    }

    // An unplugged output keeps its index and last description; the compositor closes
    // its surface.
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

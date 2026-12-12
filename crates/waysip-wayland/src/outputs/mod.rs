//! Outputs: each `wl_output` the compositor announces, with its xdg-output (where it is
//! in the layout and how big, in logical pixels), kept by smithay-client-toolkit.

use smithay_client_toolkit::output::{OutputHandler, OutputState};
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};
use waysip_core::OutputInfo;

use crate::connection::{Raw, State};

#[cfg(test)]
mod tests;

/// An output the overlay announced, in announcement order: its index is its surface's.
#[derive(Debug)]
pub(crate) struct Output {
    pub wl: wl_output::WlOutput,
    /// What it was last described as; kept when it is unplugged, so indices stay put.
    pub info: OutputInfo,
    pub has_surface: bool,
}

/// `info`, once xdg-output has given it a usable logical size: `None` before.
pub(crate) fn complete(info: OutputInfo) -> Option<OutputInfo> {
    let size = info.logical_size();
    (size.width > 0 && size.height > 0).then_some(info)
}

impl State {
    /// `wl`'s description, once it is complete.
    fn describe(&self, wl: &wl_output::WlOutput) -> Option<OutputInfo> {
        complete(waycapture_wayland::output::info(
            &self.output_state.info(wl)?,
        ))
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

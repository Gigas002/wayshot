//! Outputs: each `wl_output` the compositor announces, with its xdg-output (where it is
//! in the layout and how big, in logical pixels).

use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1;
use waysip_core::{Position, ScreenInfo, Size};

use crate::connection::State;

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
    /// Its name as xdg-output gives it.
    pub logical_name: String,
    /// Its description as xdg-output gives it.
    pub logical_description: String,
}

/// An output's xdg-output.
#[derive(Debug)]
pub(crate) struct Xdg {
    pub proxy: zxdg_output_v1::ZxdgOutputV1,
    pub size: Size,
    pub position: Position,
    pub name: String,
    pub description: String,
}

/// A `wl_output` and what it said.
#[derive(Debug)]
pub(crate) struct Output {
    pub wl: wl_output::WlOutput,
    pub name: String,
    pub description: String,
    pub mode: Size,
    pub scale: i32,
    pub xdg: Option<Xdg>,
}

impl Output {
    pub fn new(wl: wl_output::WlOutput) -> Self {
        Self {
            wl,
            name: String::new(),
            description: String::new(),
            mode: Size {
                width: 0,
                height: 0,
            },
            scale: 1,
            xdg: None,
        }
    }

    /// What the overlay needs, once its xdg-output is known.
    pub fn info(&self) -> Option<OutputInfo> {
        let xdg = self.xdg.as_ref()?;
        Some(OutputInfo {
            screen: ScreenInfo {
                position: xdg.position,
                screen_size: xdg.size,
                output_size: self.mode,
                name: self.name.clone(),
                description: self.description.clone(),
            },
            scale: self.scale.max(1),
            logical_name: xdg.name.clone(),
            logical_description: xdg.description.clone(),
        })
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
            && interface == wl_output::WlOutput::interface().name
        {
            let output = registry.bind::<wl_output::WlOutput, _, _>(name, version, qh, ());
            state.outputs.push(Output::new(output));
        }
    }
}

impl Dispatch<wl_output::WlOutput, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(output) = state.outputs.iter_mut().find(|o| o.wl == *proxy) else {
            return;
        };
        match event {
            wl_output::Event::Name { name } => output.name = name,
            wl_output::Event::Description { description } => output.description = description,
            wl_output::Event::Mode { width, height, .. } => output.mode = Size { width, height },
            wl_output::Event::Scale { factor } => output.scale = factor.max(1),
            _ => {}
        }
    }
}

impl Dispatch<zxdg_output_v1::ZxdgOutputV1, ()> for State {
    fn event(
        state: &mut Self,
        proxy: &zxdg_output_v1::ZxdgOutputV1,
        event: zxdg_output_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(xdg) = state
            .outputs
            .iter_mut()
            .filter_map(|o| o.xdg.as_mut())
            .find(|x| x.proxy == *proxy)
        else {
            return;
        };
        match event {
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                xdg.size = Size { width, height };
            }
            zxdg_output_v1::Event::LogicalPosition { x, y } => xdg.position = Position { x, y },
            zxdg_output_v1::Event::Name { name } => xdg.name = name,
            zxdg_output_v1::Event::Description { description } => xdg.description = description,
            _ => {}
        }
    }
}

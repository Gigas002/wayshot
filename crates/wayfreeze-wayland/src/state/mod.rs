//! What dispatch records: which surfaces the compositor configured or closed.

use smithay_client_toolkit::{
    compositor::CompositorHandler,
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
    },
};
use wayland_client::{
    Connection, QueueHandle, delegate_noop,
    protocol::{wl_output, wl_surface::WlSurface},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

/// The surfaces' state, as dispatch leaves it.
#[derive(Debug)]
pub(crate) struct State {
    pub(crate) registry: RegistryState,
    /// Surface enter and leave events name outputs; sctk keeps them here.
    pub(crate) outputs: OutputState,
    pub(crate) configured: Vec<WlSurface>,
    pub(crate) closed: Vec<WlSurface>,
}

delegate_noop!(State: ignore WpViewporter);
delegate_noop!(State: ignore WpViewport);
// Uploaded images' buffers: freed on unfreeze, so their release doesn't matter.
delegate_noop!(State: ignore wayland_client::protocol::wl_buffer::WlBuffer);

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers!(OutputState);
}

delegate_registry!(State);
delegate_dispatch2!(State);

impl CompositorHandler for State {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for State {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.closed.push(layer.wl_surface().clone());
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.configured.push(layer.wl_surface().clone());
    }
}

/// What binds `wl_shm` for uploads: its format events are never dispatched (only the
/// formats every compositor has are uploaded).
pub(crate) struct Formats(pub(crate) smithay_client_toolkit::shm::Shm);

impl smithay_client_toolkit::shm::ShmHandler for Formats {
    fn shm_state(&mut self) -> &mut smithay_client_toolkit::shm::Shm {
        &mut self.0
    }
}

delegate_dispatch2!(Formats);

//! The connection's state: what Wayland dispatch records. Outputs and the seat's devices
//! are kept up to date as events come; everything else is queued as [`Raw`] events for
//! [`crate::Overlay::next_event`] to act on in order.

use std::collections::VecDeque;

use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    output::OutputState,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
};

use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_keyboard::WlKeyboard,
    wl_pointer::WlPointer, wl_shm::WlShm, wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{WEnum, delegate_noop};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1::WpCursorShapeDeviceV1,
    wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::ZwlrLayerShellV1, zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
};

use crate::outputs::Output;

/// An event as Wayland delivered it, waiting to be acted on.
#[derive(Debug)]
pub(crate) enum Raw {
    Configure {
        layer: ZwlrLayerSurfaceV1,
        serial: u32,
        size: (u32, u32),
    },
    Release(WlBuffer),
    Enter {
        surface: WlSurface,
        serial: u32,
        at: (f64, f64),
    },
    Motion {
        at: (f64, f64),
    },
    Button {
        serial: u32,
        time: u32,
        state: WEnum<wayland_client::protocol::wl_pointer::ButtonState>,
    },
    Key {
        code: u32,
        pressed: bool,
    },
    Done {
        time: u32,
    },
    OutputReady(usize),
}

/// What dispatch records.
#[derive(Debug)]
pub(crate) struct State {
    pub registry: RegistryState,
    pub output_state: OutputState,
    pub outputs: Vec<Output>,
    pub pointer: Option<WlPointer>,
    pub keyboard: Option<WlKeyboard>,
    pub raw: VecDeque<Raw>,
}

delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore ZwlrLayerShellV1);
delegate_noop!(State: ignore WpCursorShapeManagerV1);
delegate_noop!(State: ignore WpCursorShapeDeviceV1);

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers!(OutputState);
}

delegate_registry!(State);
delegate_dispatch2!(State);

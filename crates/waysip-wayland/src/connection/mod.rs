//! The connection's state: what Wayland dispatch records. Outputs and the seat's devices
//! are kept up to date as events come; everything else is queued as [`Raw`] events for
//! [`crate::Overlay::next_event`] to act on in order.

use std::collections::VecDeque;

use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    output::OutputState,
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::SeatState,
};

use wayland_client::delegate_noop;
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_keyboard::WlKeyboard, wl_pointer::WlPointer, wl_shm::WlShm,
    wl_surface::WlSurface,
};

use crate::outputs::Output;

/// An event as Wayland delivered it, waiting to be acted on.
#[derive(Debug)]
pub(crate) enum Raw {
    /// A layer surface's configure, already acked.
    Configure {
        surface: WlSurface,
        size: (u32, u32),
    },
    Release(WlBuffer),
    /// A surface's preferred fractional scale, in 1/120 parts.
    Scale {
        surface: WlSurface,
        preferred: u32,
    },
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
        pressed: bool,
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
    pub seat_state: SeatState,
    pub outputs: Vec<Output>,
    pub pointer: Option<WlPointer>,
    pub keyboard: Option<WlKeyboard>,
    pub raw: VecDeque<Raw>,
}

delegate_noop!(State: ignore WlShm);

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers!(OutputState, SeatState);
}

delegate_registry!(State);
delegate_dispatch2!(State);

//! The outputs alone, without the capture protocols: for compositors that capture some
//! other way (KDE's ScreenShot2) but describe their outputs over Wayland.

use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::{delegate_dispatch2, delegate_registry, registry_handlers};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::wl_output;
use wayland_client::{Connection, QueueHandle};

use crate::{Error, Output, Result};

struct Listing {
    registry: RegistryState,
    outputs: OutputState,
}

/// The outputs `conn`'s compositor announces, in its order, each with its `wl_output` and
/// its place in the layout (xdg-output).
///
/// # Errors
///
/// [`Error::ProtocolNotFound`] without xdg-output; a dispatch error when the connection
/// breaks.
pub fn list_outputs(conn: &Connection) -> Result<Vec<Output>> {
    let (globals, mut queue) = registry_queue_init::<Listing>(conn)?;
    let missing = crate::globals::missing(&globals, &["zxdg_output_manager_v1"]);
    if !missing.is_empty() {
        return Err(Error::ProtocolNotFound(missing.join(", ")));
    }
    let qh = queue.handle();
    let mut state = Listing {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
    };
    // The outputs, then their wl_output and xdg-output events.
    queue.roundtrip(&mut state)?;
    queue.roundtrip(&mut state)?;
    let mut outputs: Vec<_> = state
        .outputs
        .outputs()
        .filter_map(|wl| Some((state.outputs.info(&wl)?, wl)))
        .collect();
    // sctk keeps them in no set order: the global's name is the announcement order.
    outputs.sort_by_key(|(info, _)| info.id);
    Ok(outputs
        .into_iter()
        .map(|(info, wl_output)| Output {
            wl_output,
            info: crate::output::info(&info),
        })
        .collect())
}

impl OutputHandler for Listing {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl ProvidesRegistryState for Listing {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_dispatch2!(Listing);
delegate_registry!(Listing);

//! The registry queue's state: the outputs and toplevels of a connection, kept current by
//! smithay-client-toolkit. Outputs plugged in or out and windows opened or closed show up
//! at the next dispatch of its queue.

#[cfg(feature = "dmabuf")]
use smithay_client_toolkit::dmabuf::{DmabufFeedback, DmabufHandler, DmabufState};
use smithay_client_toolkit::{
    delegate_dispatch2, delegate_registry,
    foreign_toplevel_list::{ForeignToplevelInfo, ForeignToplevelList, ForeignToplevelListHandler},
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
};
use wayland_client::{Connection, QueueHandle, globals::GlobalList, protocol::wl_output::WlOutput};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1;

use crate::{
    output::{self, OutputInfo},
    region::TopLevel,
};

#[cfg(all(test, unix))]
mod tests;

pub(crate) struct RegistryLists {
    registry: RegistryState,
    pub(crate) outputs: OutputState,
    toplevels: ForeignToplevelList,
    /// linux-dmabuf, for capture buffers on the GPU; unbound without the global.
    #[cfg(feature = "dmabuf")]
    pub(crate) dmabuf: DmabufState,
}

impl RegistryLists {
    pub(crate) fn new(globals: &GlobalList, qh: &QueueHandle<Self>) -> Self {
        Self {
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, qh),
            // Without ext_foreign_toplevel_list_v1 the list stays empty.
            toplevels: ForeignToplevelList::new(globals, qh),
            #[cfg(feature = "dmabuf")]
            dmabuf: DmabufState::new(globals, qh),
        }
    }

    /// Every output the compositor described completely (with a name, wl_output v4).
    pub(crate) fn outputs(&self) -> Vec<OutputInfo> {
        self.outputs
            .outputs()
            .filter_map(|wl_output| {
                let Some(info) = self.outputs.info(&wl_output) else {
                    tracing::debug!("skipping an output the compositor has not described yet");
                    return None;
                };
                let mode = info.modes.iter().find(|mode| mode.current);
                let built = output::from_parts(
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

    /// Every open toplevel the compositor described.
    pub(crate) fn toplevels(&self) -> Vec<TopLevel> {
        self.toplevels
            .toplevels()
            .iter()
            .filter_map(|handle| {
                let info = self.toplevels.info(handle)?;
                Some(toplevel(handle.clone(), &info))
            })
            .collect()
    }
}

/// A [`TopLevel`] from what the compositor sent about it; listed toplevels are open.
pub(crate) fn toplevel(handle: ExtForeignToplevelHandleV1, info: &ForeignToplevelInfo) -> TopLevel {
    TopLevel {
        handle,
        title: info.title.clone(),
        app_id: info.app_id.clone(),
        identifier: info.identifier.clone(),
        active: true,
    }
}

impl OutputHandler for RegistryLists {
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

impl ForeignToplevelListHandler for RegistryLists {
    fn foreign_toplevel_list_state(&mut self) -> &mut ForeignToplevelList {
        &mut self.toplevels
    }

    fn new_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: ExtForeignToplevelHandleV1,
    ) {
        tracing::debug!("toplevel opened: {toplevel:?}");
    }

    fn update_toplevel(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: ExtForeignToplevelHandleV1,
    ) {
    }

    fn toplevel_closed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        toplevel: ExtForeignToplevelHandleV1,
    ) {
        tracing::debug!("toplevel closed: {toplevel:?}");
    }
}

/// Capture buffers are made with `create_immed` and released by destroying them, so none of
/// these events needs handling.
#[cfg(feature = "dmabuf")]
impl DmabufHandler for RegistryLists {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf
    }

    fn dmabuf_feedback(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_dmabuf_feedback_v1::ZwpLinuxDmabufFeedbackV1,
        _: DmabufFeedback,
    ) {
    }

    fn created(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
        _: wayland_client::protocol::wl_buffer::WlBuffer,
    ) {
    }

    fn failed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        params: &wayland_protocols::wp::linux_dmabuf::zv1::client::zwp_linux_buffer_params_v1::ZwpLinuxBufferParamsV1,
    ) {
        tracing::error!("the compositor refused a dmabuf buffer: {params:?}");
    }

    fn released(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wayland_client::protocol::wl_buffer::WlBuffer,
    ) {
    }
}

impl ProvidesRegistryState for RegistryLists {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers!(OutputState);
}

delegate_registry!(RegistryLists);
delegate_dispatch2!(RegistryLists);

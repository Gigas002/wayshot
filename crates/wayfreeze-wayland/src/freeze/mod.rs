//! Showing captured buffers over every output, and taking them away.

use smithay_client_toolkit::{
    compositor::CompositorState,
    output::OutputState,
    registry::RegistryState,
    shell::{
        WaylandSurface,
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface},
    },
};
use waycapture_wayland::{CapturedBuffer, Output, WayshotConnection, output::core_transform_to_wl};
use wayland_client::EventQueue;
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use crate::{Error, state::State};

/// The frozen outputs: their overlays stay up until this is dropped or [`Freeze::unfreeze`]d.
/// The buffers shown must outlive it.
#[derive(Debug)]
pub struct Freeze {
    queue: EventQueue<State>,
    state: State,
    surfaces: Vec<(LayerSurface, Option<WpViewport>)>,
}

/// Shows each output's buffer over it, on the overlay layer, and waits until every one is
/// configured and committed. `capture` is the connection the buffers were captured on.
pub fn freeze(
    capture: &WayshotConnection,
    buffers: &[(Output, CapturedBuffer)],
) -> Result<Freeze, Error> {
    let queue = capture.conn.new_event_queue();
    let qh = queue.handle();
    let globals = &capture.globals;
    let compositor = CompositorState::bind(globals, &qh)
        .map_err(|_| Error::MissingProtocol("wl_compositor".to_string()))?;
    let layer_shell = LayerShell::bind(globals, &qh)
        .map_err(|_| Error::MissingProtocol("zwlr_layer_shell_v1".to_string()))?;
    // Without it, a buffer shows at the output's buffer scale: right on unscaled outputs.
    let viewporter = globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ()).ok();
    let mut freeze = Freeze {
        queue,
        state: State {
            registry: RegistryState::new(globals),
            outputs: OutputState::new(globals, &qh),
            configured: Vec::new(),
            closed: Vec::new(),
        },
        surfaces: Vec::with_capacity(buffers.len()),
    };

    for (output, _) in buffers {
        let layer = layer_shell.create_layer_surface(
            &qh,
            compositor.create_surface(&qh),
            Layer::Overlay,
            Some("wayfreeze"),
            Some(&output.wl_output),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        // The first configure comes after a commit without a buffer.
        layer.commit();
        freeze.surfaces.push((layer, None));
    }

    while let Some(index) = freeze.unconfigured() {
        let surface = freeze.surfaces[index].0.wl_surface().clone();
        if freeze.state.closed.contains(&surface) {
            return Err(Error::Closed(buffers[index].0.info.name.clone()));
        }
        freeze.queue.blocking_dispatch(&mut freeze.state)?;
    }

    for ((layer, viewport), (output, buffer)) in freeze.surfaces.iter_mut().zip(buffers) {
        let surface = layer.wl_surface();
        surface.set_buffer_transform(core_transform_to_wl(buffer.transform()));
        surface.attach(Some(buffer.wl_buffer()), 0, 0);
        if let Some(viewporter) = &viewporter {
            let size = output.info.logical_size();
            let shown = viewporter.get_viewport(surface, &qh, ());
            shown.set_destination(
                i32::try_from(size.width).unwrap_or(i32::MAX),
                i32::try_from(size.height).unwrap_or(i32::MAX),
            );
            *viewport = Some(shown);
        }
        surface.commit();
    }
    freeze.queue.roundtrip(&mut freeze.state)?;
    Ok(freeze)
}

impl Freeze {
    /// The first surface the compositor hasn't configured yet.
    fn unconfigured(&self) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|(layer, _)| !self.state.configured.contains(layer.wl_surface()))
    }

    /// Removes the overlays and waits until the compositor has taken them away.
    pub fn unfreeze(mut self) -> Result<(), Error> {
        self.remove();
        self.queue.roundtrip(&mut self.state)?;
        Ok(())
    }

    fn remove(&mut self) {
        for (layer, viewport) in self.surfaces.drain(..) {
            if let Some(viewport) = viewport {
                viewport.destroy();
            }
            // Unmap first, so nothing shows a buffer about to go away.
            layer.wl_surface().attach(None, 0, 0);
            layer.commit();
        }
    }
}

impl Drop for Freeze {
    fn drop(&mut self) {
        self.remove();
        let _ = self.queue.roundtrip(&mut self.state);
    }
}

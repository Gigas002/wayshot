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
use waycapture_wayland::shm::{Image, Pool, upload_format};
use waycapture_wayland::{CapturedBuffer, Output, WayshotConnection, output::core_transform_to_wl};
use wayland_client::globals::{GlobalList, registry_queue_init};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_output};
use wayland_client::{Connection, EventQueue};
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
    /// Images uploaded for [`freeze_images`]: their buffers go after the overlays.
    uploads: Vec<(Pool, WlBuffer)>,
}

/// What one overlay shows.
struct Shown<'a> {
    output: &'a Output,
    buffer: &'a WlBuffer,
    transform: wl_output::Transform,
}

/// Shows each output's buffer over it, on the overlay layer, and waits until every one is
/// configured and committed. `capture` is the connection the buffers were captured on.
pub fn freeze(
    capture: &WayshotConnection,
    buffers: &[(Output, CapturedBuffer)],
) -> Result<Freeze, Error> {
    let shown = buffers
        .iter()
        .map(|(output, buffer)| Shown {
            output,
            buffer: buffer.wl_buffer(),
            transform: core_transform_to_wl(buffer.transform()),
        })
        .collect::<Vec<_>>();
    let queue = capture.conn.new_event_queue();
    show(queue, &capture.globals, &shown)
}

/// Shows each output's image over it, upright, as [`freeze`] does buffers: the images are
/// uploaded into shared memory first (for a compositor that captures into images, KWin).
///
/// # Errors
///
/// [`Error::Image`] for an image whose bytes don't fill its size, [`Error::Format`] for
/// one not in 8-bit RGB; [`Error::Shm`];
/// [`Error::Globals`]; as [`freeze`].
pub fn freeze_images(conn: &Connection, images: &[(Output, Image<'_>)]) -> Result<Freeze, Error> {
    let (globals, queue) = registry_queue_init::<State>(conn)?;
    let globals = &globals;
    let qh = queue.handle();
    let formats = conn.new_event_queue::<crate::state::Formats>();
    let shm = smithay_client_toolkit::shm::Shm::bind(globals, &formats.handle())
        .map_err(|_| Error::MissingProtocol("wl_shm".to_string()))?;
    let mut uploads = Vec::with_capacity(images.len());
    for (output, image) in images {
        let layout = image
            .layout()
            .ok_or_else(|| Error::Image(output.info.name.clone()))?;
        let (format, swap) =
            upload_format(image.format).ok_or_else(|| Error::Format(output.info.name.clone()))?;
        let mut pool = Pool::new(&shm, &layout)?;
        image.copy_into(&layout, pool.bytes(), swap);
        let buffer = pool.buffer(&layout, format, (), &qh);
        uploads.push((pool, buffer));
    }
    let shown = images
        .iter()
        .zip(&uploads)
        .map(|((output, _), (_, buffer))| Shown {
            output,
            buffer,
            transform: wl_output::Transform::Normal,
        })
        .collect::<Vec<_>>();
    match show(queue, globals, &shown) {
        Ok(mut freeze) => {
            freeze.uploads = uploads;
            Ok(freeze)
        }
        Err(e) => {
            uploads.iter().for_each(|(_, buffer)| buffer.destroy());
            Err(e)
        }
    }
}

/// Shows `shown` on overlays made on `queue`.
fn show(
    queue: EventQueue<State>,
    globals: &GlobalList,
    shown: &[Shown<'_>],
) -> Result<Freeze, Error> {
    let qh = queue.handle();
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
        surfaces: Vec::with_capacity(shown.len()),
        uploads: Vec::new(),
    };

    for Shown { output, .. } in shown {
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
            return Err(Error::Closed(shown[index].output.info.name.clone()));
        }
        freeze.queue.blocking_dispatch(&mut freeze.state)?;
    }

    for ((layer, viewport), shown) in freeze.surfaces.iter_mut().zip(shown) {
        let output = shown.output;
        let surface = layer.wl_surface();
        surface.set_buffer_transform(shown.transform);
        surface.attach(Some(shown.buffer), 0, 0);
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
        let done = self.queue.roundtrip(&mut self.state);
        self.release();
        done?;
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

    /// Destroys the uploaded buffers, once nothing shows them.
    fn release(&mut self) {
        for (_, buffer) in self.uploads.drain(..) {
            buffer.destroy();
        }
    }
}

impl Drop for Freeze {
    fn drop(&mut self) {
        self.remove();
        let _ = self.queue.roundtrip(&mut self.state);
        self.release();
    }
}

//! The overlay: one layer-shell surface per output, above everything, taking the keyboard,
//! each over a buffer the caller draws on.

use smithay_client_toolkit::compositor::{CompositorState, Region};
use smithay_client_toolkit::globals::ProvidesBoundGlobal;
use smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface,
};
use smithay_client_toolkit::subcompositor::SubcompositorState;
use wayland_client::globals::{BindError, GlobalList, registry_queue_init};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_output, wl_shm::WlShm};
use wayland_client::{Connection, EventQueue, Proxy};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::WpFractionalScaleV1,
};
use wayland_protocols::wp::single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1;
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

use crate::buffer::Buffer;
use crate::connection::{Raw, State};
use crate::cursor::Cursor;
use crate::scene::{Part, Parts, Scene};
use crate::{Event, WaylandError};
use waysip_core::OutputInfo;

#[cfg(test)]
mod tests;

/// The `zwlr_layer_shell_v1` smithay-client-toolkit bound (at version 4 at most).
fn layer_shell_proxy(layer_shell: &LayerShell) -> Option<ZwlrLayerShellV1> {
    <LayerShell as ProvidesBoundGlobal<ZwlrLayerShellV1, 4>>::bound_global(layer_shell).ok()
}

/// Makes the canvas for output `index` over `buffer`, `(width, height)` pixels at `scale`.
type MakeCanvas<C> = Box<dyn FnMut(usize, Buffer, (i32, i32), f64) -> Result<C, String>>;

/// How many pixels a logical pixel is at a fractional scale of `preferred` / 120.
pub(crate) fn fractional(preferred: u32) -> f64 {
    f64::from(preferred.max(1)) / 120.0
}

/// A buffer's size in pixels for `logical` pixels at `scale`, rounded as fractional-scale
/// asks; `None` past `i32`.
pub(crate) fn pixels((width, height): (i32, i32), scale: f64) -> Option<(i32, i32)> {
    let at = |v: i32| {
        let px = (f64::from(v) * scale).round();
        (px >= 0.0 && px <= f64::from(i32::MAX)).then_some(px as i32)
    };
    Some((at(width)?, at(height)?))
}

/// One output's surface.
struct Surface<C> {
    /// Its layer surface, with its `wl_surface`: both destroyed when it drops.
    layer: LayerSurface,
    buffer: WlBuffer,
    canvas: C,
    /// Whether its first buffer is attached (after its first configure).
    inited: bool,
    /// Whether the compositor holds the buffer (until it releases it).
    busy: bool,
    /// Whether its first configure came: buffers are attached only after it.
    configured: bool,
    /// Whether its buffer is the wrong size or scale, to be made again once released.
    stale: bool,
    /// Its size in logical pixels.
    size: (i32, i32),
    /// How many pixels a logical pixel is: the compositor's preferred fractional scale, or
    /// the output's integer one.
    scale: f64,
    /// Its fractional-scale object, when the compositor has the protocol.
    fractional: Option<WpFractionalScaleV1>,
    /// Its size on the output, in logical pixels: the buffer is shown at it.
    viewport: WpViewport,
    /// A scene's solid rectangles and images, when one is shown instead of the canvas.
    solids: Vec<Part>,
    images: Vec<Part>,
    /// Whether it shows a scene (its own buffer clear), not the canvas.
    scene: bool,
}

/// A connection showing (or about to show) the overlay, with canvases of type `C`.
pub struct Overlay<C> {
    conn: Connection,
    _globals: GlobalList,
    queue: EventQueue<State>,
    state: State,
    compositor: CompositorState,
    shm: smithay_client_toolkit::shm::Shm,
    layer_shell: LayerShell,
    cursor: Cursor,
    parts: Parts,
    fractional_scale: Option<WpFractionalScaleManagerV1>,
    surfaces: Vec<Surface<C>>,
    /// Buffers made again while the compositor held them: destroyed once it lets go.
    retired: Vec<WlBuffer>,
    /// What a surface showing a scene shows itself: one clear pixel in shared memory. Not a
    /// single-pixel buffer: compositors skip clear ones as invisible, and an invisible
    /// surface gets no frame callbacks.
    clear: Option<(Buffer, WlBuffer)>,
    make: Option<MakeCanvas<C>>,
    /// The output the pointer entered last.
    current: usize,
    /// The serial of the last pointer enter or button, to set the cursor with.
    serial: Option<u32>,
    /// Whether the cursor shows the crosshair, once set.
    crosshair: Option<bool>,
    /// Whether a frame callback is outstanding.
    frame_pending: bool,
    /// Whether teardown has already run.
    closed: bool,
}

impl<C> std::fmt::Debug for Overlay<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Overlay")
            .field("outputs", &self.state.outputs.len())
            .field("surfaces", &self.surfaces.len())
            .field("current", &self.current)
            .finish_non_exhaustive()
    }
}

impl<C> Drop for Overlay<C> {
    fn drop(&mut self) {
        self.teardown();
    }
}

impl<C> Overlay<C> {
    /// Connects to the compositor `WAYLAND_DISPLAY` names, or uses `conn`, binds what the
    /// overlay needs and reads the outputs.
    ///
    /// # Errors
    ///
    /// [`WaylandError::Connect`] without a compositor; [`WaylandError::Protocol`] when it
    /// lacks the compositor, subcompositor, viewporter, single-pixel-buffer, cursor-shape,
    /// shm, seat, xdg-output or wlr-layer-shell globals.
    pub fn connect(conn: Option<Connection>) -> Result<Self, WaylandError> {
        let conn =
            waycapture_wayland::connect(conn).map_err(|e| WaylandError::Connect(e.to_string()))?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn)
            .map_err(|e| WaylandError::Connect(e.to_string()))?;
        let qh = queue.handle();

        let compositor = CompositorState::bind(&globals, &qh)?;
        let cursor = Cursor::new(CursorShapeManager::bind(&globals, &qh)?);
        let shm =
            smithay_client_toolkit::shm::Shm::from(globals.bind::<WlShm, _, _>(&qh, 1..=1, ())?);
        // smithay-client-toolkit binds the seat and xdg-output itself, and does without
        // them: waysip can't.
        if !waycapture_wayland::globals::missing(&globals, &["wl_seat", "zxdg_output_manager_v1"])
            .is_empty()
        {
            return Err(WaylandError::Protocol(BindError::NotPresent));
        }
        let layer_shell = LayerShell::bind(&globals, &qh)?;
        let parts = Parts::new(
            SubcompositorState::bind(compositor.wl_compositor().clone(), &globals, &qh)?,
            globals.bind::<WpViewporter, _, _>(&qh, 1..=1, ())?,
            globals.bind::<WpSinglePixelBufferManagerV1, _, _>(&qh, 1..=1, ())?,
            Region::new(&compositor).map_err(|_| WaylandError::Protocol(BindError::NotPresent))?,
            smithay_client_toolkit::shm::Shm::from(shm.wl_shm().clone()),
        );
        // Optional: without it buffers are drawn at the output's integer scale.
        let fractional_scale = globals
            .bind::<WpFractionalScaleManagerV1, _, _>(&qh, 1..=1, ())
            .ok();
        // Version 3 is needed for exclusive keyboard interactivity.
        if layer_shell_proxy(&layer_shell).is_some_and(|global| global.version() < 3) {
            return Err(WaylandError::Protocol(BindError::UnsupportedVersion));
        }
        let mut state = State {
            registry: smithay_client_toolkit::registry::RegistryState::new(&globals),
            output_state: smithay_client_toolkit::output::OutputState::new(&globals, &qh),
            seat_state: smithay_client_toolkit::seat::SeatState::new(&globals, &qh),
            outputs: Vec::new(),
            pointer: None,
            keyboard: None,
            raw: std::collections::VecDeque::new(),
        };
        queue.roundtrip(&mut state)?;
        // The outputs there already are no news: `show` covers them.
        state.raw.clear();

        Ok(Self {
            conn,
            _globals: globals,
            queue,
            state,
            compositor,
            shm,
            layer_shell,
            cursor,
            parts,
            fractional_scale,
            surfaces: Vec::new(),
            retired: Vec::new(),
            clear: None,
            make: None,
            current: 0,
            serial: None,
            crosshair: None,
            frame_pending: false,
            closed: false,
        })
    }

    /// The outputs, in the order of the surfaces.
    pub fn outputs(&self) -> Vec<OutputInfo> {
        self.state.outputs.iter().map(|o| o.info.clone()).collect()
    }

    /// Shows a surface on every output, each over a buffer `make` makes a canvas of (and
    /// paints first). `make` is kept: a surface reconfigured to another size, or a
    /// hot-plugged output, gets a buffer and canvas from it.
    ///
    /// # Errors
    ///
    /// [`WaylandError::Buffer`] and [`WaylandError::Canvas`].
    pub fn show(
        &mut self,
        make: impl FnMut(usize, Buffer, (i32, i32), f64) -> Result<C, String> + 'static,
    ) -> Result<(), WaylandError> {
        let mut make: MakeCanvas<C> = Box::new(make);
        let outputs: Vec<_> = self
            .state
            .outputs
            .iter()
            .enumerate()
            .map(|(i, o)| (i, o.wl.clone(), o.info.clone()))
            .collect();
        for (output_idx, wl, info) in outputs {
            self.add_surface(&mut make, &wl, &info)?;
            self.state.outputs[output_idx].has_surface = true;
        }
        self.make = Some(make);
        Ok(())
    }

    /// Creates a layer surface, buffer and canvas for one output and appends it to
    /// `self.surfaces`.
    fn add_surface(
        &mut self,
        make: &mut MakeCanvas<C>,
        wl: &wl_output::WlOutput,
        info: &OutputInfo,
    ) -> Result<(), WaylandError> {
        let index = self.surfaces.len();
        let qh = self.queue.handle();
        let surface = self.compositor.create_surface(&qh);
        let size = info.logical_size();
        let layer = self.layer_shell.create_layer_surface(
            &qh,
            surface,
            Layer::Overlay,
            Some("osk"),
            Some(wl),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(size.width, size.height);
        // Buffers are drawn at the output's resolution (HiDPI) and shown at its logical size.
        let viewport = self
            .parts
            .viewporter
            .get_viewport(layer.wl_surface(), &qh, ());
        viewport.set_destination(
            i32::try_from(size.width).unwrap_or(i32::MAX).max(1),
            i32::try_from(size.height).unwrap_or(i32::MAX).max(1),
        );
        // The first configure comes after a commit without a buffer.
        layer.commit();
        // Too big for i32 saturates, and the buffer refuses it, naming the size.
        let logical = (
            i32::try_from(size.width).unwrap_or(i32::MAX),
            i32::try_from(size.height).unwrap_or(i32::MAX),
        );
        let fractional = self.fractional_scale.as_ref().map(|manager| {
            manager.get_fractional_scale(layer.wl_surface(), &qh, layer.wl_surface().clone())
        });
        let scale = f64::from(info.scale.max(1));
        let (buffer, canvas) = self.new_buffer(make, index, logical, scale)?;
        self.surfaces.push(Surface {
            layer,
            buffer,
            canvas,
            inited: false,
            busy: false,
            configured: false,
            stale: false,
            size: logical,
            scale,
            fractional,
            viewport,
            solids: Vec::new(),
            images: Vec::new(),
            scene: false,
        });
        Ok(())
    }

    /// A buffer of `logical` size at `scale` for output `index`, with its canvas.
    fn new_buffer(
        &self,
        make: &mut MakeCanvas<C>,
        index: usize,
        (width, height): (i32, i32),
        scale: f64,
    ) -> Result<(WlBuffer, C), WaylandError> {
        let pixels = pixels((width, height), scale).ok_or_else(|| WaylandError::Buffer {
            width,
            height,
            source: std::io::Error::other("too big"),
        })?;
        let (memory, buffer) = Buffer::new(&self.shm, &self.queue.handle(), pixels)?;
        let canvas = match make(index, memory, pixels, scale) {
            Ok(canvas) => canvas,
            Err(reason) => {
                buffer.destroy();
                return Err(WaylandError::Canvas {
                    output: index,
                    reason,
                });
            }
        };
        Ok((buffer, canvas))
    }

    /// The next event, waiting for one. Configures and buffer releases are handled here,
    /// and so are the cursor's serial and the frame callback, in the order they came.
    ///
    /// # Errors
    ///
    /// [`WaylandError::Dispatch`] when the connection fails; a new buffer's errors.
    pub fn next_event(&mut self) -> Result<Event, WaylandError> {
        loop {
            if let Some(event) = self.next_queued()? {
                return Ok(event);
            }
            self.queue.blocking_dispatch(&mut self.state)?;
        }
    }

    /// The next event of those already read from the compositor, without waiting: `None`
    /// once they are all taken. Events come in batches (all the compositor sent at once);
    /// this takes the rest of the current one.
    ///
    /// # Errors
    ///
    /// A new buffer's errors.
    pub fn next_queued(&mut self) -> Result<Option<Event>, WaylandError> {
        while let Some(raw) = self.state.raw.pop_front() {
            if let Some(event) = self.apply(raw)? {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    fn apply(&mut self, raw: Raw) -> Result<Option<Event>, WaylandError> {
        Ok(match raw {
            // smithay-client-toolkit acked it as it came.
            Raw::Configure { surface, size } => match self.index_of(&surface) {
                Some(index) => self.reconfigure(index, size)?,
                None => None,
            },
            Raw::Scale { surface, preferred } => match self.index_of(&surface) {
                Some(index) => {
                    let scale = fractional(preferred);
                    let s = &mut self.surfaces[index];
                    if s.scale != scale {
                        s.scale = scale;
                        s.stale = true;
                    }
                    self.renew(index)?
                }
                None => None,
            },
            Raw::Release(buffer) => {
                if let Some(at) = self.retired.iter().position(|b| *b == buffer) {
                    self.retired.swap_remove(at).destroy();
                } else if let Some(s) = self.surfaces.iter_mut().find(|s| s.buffer == buffer) {
                    s.busy = false;
                }
                None
            }
            Raw::Enter {
                surface,
                serial,
                at: (x, y),
            } => {
                let output = self
                    .surfaces
                    .iter()
                    .position(|s| s.layer.wl_surface() == &surface);
                output.map(|output| {
                    self.current = output;
                    self.serial = Some(serial);
                    // Entering a surface takes the cursor's look afresh.
                    self.crosshair = None;
                    Event::Entered { output, x, y }
                })
            }
            Raw::Motion { at: (x, y) } => Some(Event::Moved { x, y }),
            Raw::Button {
                serial,
                time,
                pressed,
            } => {
                self.serial = Some(serial);
                Some(Event::Button { pressed, time })
            }
            Raw::Key { code, pressed } => Some(Event::Key { code, pressed }),
            Raw::Done { time } => {
                self.frame_pending = false;
                Some(Event::Frame { time })
            }
            Raw::OutputReady(index) => {
                let pending = self
                    .state
                    .outputs
                    .get(index)
                    .and_then(|o| (!o.has_surface).then(|| (o.wl.clone(), o.info.clone())));
                if let Some((wl, info)) = pending
                    && let Some(mut make) = self.make.take()
                {
                    let added = self.add_surface(&mut make, &wl, &info);
                    self.make = Some(make);
                    added?;
                    self.state.outputs[index].has_surface = true;
                    Some(Event::OutputAdded(Box::new(info)))
                } else {
                    None
                }
            }
        })
    }

    /// The index of the surface that is `surface`.
    fn index_of(&self, surface: &wayland_client::protocol::wl_surface::WlSurface) -> Option<usize> {
        self.surfaces
            .iter()
            .position(|s| s.layer.wl_surface() == surface)
    }

    /// After a configure: the size it gives, and the first attach.
    fn reconfigure(
        &mut self,
        index: usize,
        (width, height): (u32, u32),
    ) -> Result<Option<Event>, WaylandError> {
        let surface = &mut self.surfaces[index];
        surface.configured = true;
        if width > 0 && height > 0 {
            let size = (
                i32::try_from(width).unwrap_or(i32::MAX),
                i32::try_from(height).unwrap_or(i32::MAX),
            );
            surface.viewport.set_destination(size.0, size.1);
            if size != surface.size {
                surface.size = size;
                surface.stale = true;
            }
        }
        self.renew(index)
    }

    /// Makes output `index`'s buffer again when it is stale (the old one is destroyed once
    /// the compositor lets go of it), and attaches a buffer not attached yet once
    /// configured. [`Event::Redraw`] when a buffer is attached for the first time or was
    /// made again: its canvas is as the caller made it, to be drawn.
    fn renew(&mut self, index: usize) -> Result<Option<Event>, WaylandError> {
        let mut renewed = false;
        let surface = &self.surfaces[index];
        if surface.stale
            && let Some(mut make) = self.make.take()
        {
            let (size, scale) = (surface.size, surface.scale);
            let made = self.new_buffer(&mut make, index, size, scale);
            self.make = Some(make);
            let (buffer, canvas) = made?;
            let surface = &mut self.surfaces[index];
            let old = std::mem::replace(&mut surface.buffer, buffer);
            surface.canvas = canvas;
            if surface.busy {
                self.retired.push(old);
            } else {
                old.destroy();
            }
            let surface = &mut self.surfaces[index];
            surface.busy = false;
            surface.stale = false;
            surface.inited = false;
            renewed = surface.configured;
        }
        let surface = &mut self.surfaces[index];
        if surface.configured && !surface.inited {
            // A scene keeps its clear buffer: the canvas shows when next presented.
            if !surface.scene {
                let wl_surface = surface.layer.wl_surface();
                wl_surface.attach(Some(&surface.buffer), 0, 0);
                wl_surface.commit();
                surface.busy = true;
            }
            surface.inited = true;
            renewed = true;
        }
        Ok(renewed.then_some(Event::Redraw { output: index }))
    }

    /// How many surfaces are shown.
    pub fn surfaces(&self) -> usize {
        self.surfaces.len()
    }

    /// Output `index`'s canvas.
    pub fn canvas(&self, index: usize) -> Option<&C> {
        self.surfaces.get(index).map(|s| &s.canvas)
    }

    /// Whether output `index`'s surface has shown its first buffer.
    pub fn is_inited(&self, index: usize) -> bool {
        self.surfaces.get(index).is_some_and(|s| s.inited)
    }

    /// The output the pointer entered last.
    pub fn current(&self) -> usize {
        self.current
    }

    /// Shows what was drawn on output `index`'s canvas, repainting `[x, y, width, height]`
    /// (logical pixels).
    pub fn present(&mut self, index: usize, [x, y, width, height]: [i32; 4]) {
        if let Some(s) = self.surfaces.get_mut(index) {
            let wl_surface = s.layer.wl_surface();
            if s.scene {
                Parts::hide(&mut s.solids);
                Parts::hide(&mut s.images);
                s.scene = false;
                wl_surface.damage(0, 0, i32::MAX, i32::MAX);
            }
            wl_surface.attach(Some(&s.buffer), 0, 0);
            wl_surface.damage(x, y, width, height);
            wl_surface.commit();
            s.busy = true;
        }
    }

    /// Shows `scene` on output `index` instead of its canvas: solid rectangles and images
    /// on subsurfaces over a clear surface, all at once.
    ///
    /// # Errors
    ///
    /// [`WaylandError::Buffer`] when an image's memory can't be made.
    pub fn present_scene(&mut self, index: usize, scene: &Scene<'_>) -> Result<(), WaylandError> {
        let qh = self.queue.handle();
        let clear = match &self.clear {
            Some((_, buffer)) => buffer.clone(),
            None => {
                // Shared memory starts zeroed: clear.
                let (memory, buffer) = Buffer::new(&self.shm, &qh, (1, 1))?;
                self.clear.insert((memory, buffer)).1.clone()
            }
        };
        let Some(s) = self.surfaces.get_mut(index) else {
            return Ok(());
        };
        let wl_surface = s.layer.wl_surface().clone();
        self.parts
            .show(&wl_surface, &mut s.solids, &mut s.images, scene, &qh)?;
        if !s.scene {
            wl_surface.attach(Some(&clear), 0, 0);
            wl_surface.damage_buffer(0, 0, 1, 1);
            s.scene = true;
        }
        wl_surface.commit();
        Ok(())
    }

    /// Asks for an [`Event::Frame`] on the surface the pointer is on, unless one is already
    /// coming: however fast input arrives, there is one frame per frame of the compositor,
    /// drawing the latest state. Returns whether it asked.
    pub fn request_frame(&mut self) -> bool {
        if self.frame_pending {
            return false;
        }
        let Some(s) = self.surfaces.get(self.current) else {
            return false;
        };
        let wl_surface = s.layer.wl_surface();
        // Compositors send frame callbacks only to surfaces they show: a scene's backdrop
        // covers the surface under it, so the callback goes on a part shown (solids don't
        // overlap: each shows). Parts are synchronized: the surface's commit applies it.
        let part = s
            .solids
            .iter()
            .chain(&s.images)
            .find(|p| p.is_shown())
            .map(|p| &p.surface);
        let target = part.unwrap_or(wl_surface);
        target.frame(
            &self.queue.handle(),
            smithay_client_toolkit::compositor::FrameCallbackData(target.clone()),
        );
        if part.is_some() {
            target.commit();
        }
        wl_surface.commit();
        self.frame_pending = true;
        true
    }

    /// Shows the crosshair, or the default cursor, unless it already shows it. Needs a
    /// pointer enter or button first.
    pub fn set_crosshair(&mut self, crosshair: bool) {
        let (Some(serial), Some(pointer)) = (self.serial, self.state.pointer.as_ref()) else {
            return;
        };
        if self.crosshair == Some(crosshair) {
            return;
        }
        self.crosshair = Some(crosshair);
        self.cursor
            .set(crosshair, pointer, serial, &self.queue.handle());
    }

    fn teardown(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        // Dropping a layer surface destroys it, then its wl_surface.
        for s in self.surfaces.drain(..) {
            if let Some(fractional) = s.fractional {
                fractional.destroy();
            }
            drop(s.solids);
            drop(s.images);
            s.viewport.destroy();
            drop(s.layer);
            s.buffer.destroy();
        }
        if let Some((_, buffer)) = self.clear.take() {
            buffer.destroy();
        }
        for buffer in self.retired.drain(..) {
            buffer.destroy();
        }
        if let Some(pointer) = self.state.pointer.take()
            && pointer.version() >= 3
        {
            pointer.release();
        }
        if let Some(keyboard) = self.state.keyboard.take()
            && keyboard.version() >= 3
        {
            keyboard.release();
        }
        self.cursor.destroy();
        if let Some(layer_shell) = layer_shell_proxy(&self.layer_shell) {
            layer_shell.destroy();
        }
        // Without this the destroys could sit unsent on a connection the caller keeps,
        // and the overlay stay on screen.
        let _ = self.queue.roundtrip(&mut self.state);
    }

    /// Takes the overlay down: destroys the objects it made on the connection (surfaces,
    /// buffers, the pointer and keyboard, the protocol managers) and waits for the compositor
    /// to process that, so the overlay is off screen on a connection the caller keeps. The
    /// outputs, their xdg-outputs (smithay-client-toolkit's) and the seat stay bound until
    /// the connection closes.
    pub fn close(mut self) {
        self.teardown();
    }

    /// The connection.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

//! The overlay: one layer-shell surface per output, above everything, taking the keyboard,
//! each over a buffer the caller draws on.

use wayland_client::globals::{GlobalList, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_output, wl_seat::WlSeat, wl_shm::WlShm,
    wl_surface::WlSurface,
};
use wayland_client::{Connection, EventQueue, Proxy, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1},
};

use crate::buffer::{self, Buffer};
use crate::connection::{Raw, State};
use crate::cursor::{self, Cursor};
use crate::outputs::{Output, OutputInfo, Xdg};
use crate::{Event, WaylandError};
use wayland_client::protocol::wl_pointer;

/// Makes the canvas for output `index` over `buffer`, `(width, height)` pixels at `scale`.
type MakeCanvas<C> = Box<dyn FnMut(usize, Buffer, (i32, i32), i32) -> Result<C, String>>;

/// One output's surface.
struct Surface<C> {
    layer: ZwlrLayerSurfaceV1,
    surface: WlSurface,
    cursor_surface: WlSurface,
    buffer: WlBuffer,
    canvas: C,
    /// Whether its first buffer is attached (after its first configure).
    inited: bool,
    /// Whether the compositor holds the buffer (until it releases it).
    busy: bool,
    scale: i32,
}

/// A connection showing (or about to show) the overlay, with canvases of type `C`.
pub struct Overlay<C> {
    conn: Connection,
    _globals: GlobalList,
    queue: EventQueue<State>,
    state: State,
    compositor: WlCompositor,
    shm: WlShm,
    layer_shell: ZwlrLayerShellV1,
    xdg_outputs: ZxdgOutputManagerV1,
    cursor: Cursor,
    surfaces: Vec<Surface<C>>,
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
    /// lacks the compositor, shm, seat, xdg-output or wlr-layer-shell globals;
    /// [`WaylandError::Cursor`] with neither cursor-shape nor a cursor theme.
    pub fn connect(conn: Option<Connection>) -> Result<Self, WaylandError> {
        let conn = match conn {
            Some(conn) => conn,
            None => {
                Connection::connect_to_env().map_err(|e| WaylandError::Connect(e.to_string()))?
            }
        };
        let (globals, mut queue) = registry_queue_init::<State>(&conn)
            .map_err(|e| WaylandError::Connect(e.to_string()))?;
        let mut state = State::default();
        let qh = queue.handle();

        let compositor = globals.bind::<WlCompositor, _, _>(&qh, 1..=5, ())?;
        let shape = globals
            .bind::<WpCursorShapeManagerV1, _, _>(&qh, 1..=1, ())
            .ok();
        let shm = globals.bind::<WlShm, _, _>(&qh, 1..=1, ())?;
        let cursor = cursor::choose(shape, || cursor::theme_image(&conn, &shm))?;
        // Version 3 is needed to release the pointer and keyboard again.
        globals.bind::<WlSeat, _, _>(&qh, 1..=5, ())?;
        let xdg_outputs = globals.bind::<ZxdgOutputManagerV1, _, _>(&qh, 1..=3, ())?;
        let layer_shell = globals.bind::<ZwlrLayerShellV1, _, _>(&qh, 3..=4, ())?;

        // Bind existing outputs directly from the initial global list and request their
        // xdg-outputs right away, avoiding a second registry roundtrip.
        for global in globals.contents().clone_list() {
            if global.interface == wl_output::WlOutput::interface().name {
                let wl = globals.registry().bind::<wl_output::WlOutput, _, _>(
                    global.name,
                    global.version.min(4),
                    &qh,
                    (),
                );
                let mut output = Output::new(global.name, wl);
                output.xdg = Some(Xdg {
                    proxy: xdg_outputs.get_xdg_output(&output.wl, &qh, ()),
                    size: waysip_core::Size {
                        width: 0,
                        height: 0,
                    },
                    position: waysip_core::Position { x: 0, y: 0 },
                    name: String::new(),
                    description: String::new(),
                });
                output.announced = true;
                state.outputs.push(output);
            }
        }
        queue.roundtrip(&mut state)?;

        Ok(Self {
            conn,
            _globals: globals,
            queue,
            state,
            compositor,
            shm,
            layer_shell,
            xdg_outputs,
            cursor,
            surfaces: Vec::new(),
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
        self.state.outputs.iter().filter_map(|o| o.info()).collect()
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
        make: impl FnMut(usize, Buffer, (i32, i32), i32) -> Result<C, String> + 'static,
    ) -> Result<(), WaylandError> {
        let mut make: MakeCanvas<C> = Box::new(make);
        let outputs: Vec<_> = self
            .state
            .outputs
            .iter()
            .enumerate()
            .filter_map(|(i, o)| Some((i, o.wl.clone(), o.info()?)))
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
        let surface = self.compositor.create_surface(&qh, ());
        let size = info.screen.screen_size;
        let layer = self.layer_shell.get_layer_surface(
            &surface,
            Some(wl),
            Layer::Overlay,
            "osk".to_owned(),
            &qh,
            (),
        );
        layer.set_anchor(Anchor::all());
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(size.width as u32, size.height as u32);
        // Draw at the output's resolution (HiDPI) instead of being scaled up.
        if self.compositor.version() >= 3 {
            surface.set_buffer_scale(info.scale);
        }
        // The first configure comes after a commit without a buffer.
        surface.commit();
        let (buffer, canvas) =
            self.new_buffer(make, index, (size.width, size.height), info.scale)?;
        let cursor_surface = self.compositor.create_surface(&qh, ());
        self.surfaces.push(Surface {
            layer,
            surface,
            cursor_surface,
            buffer,
            canvas,
            inited: false,
            busy: true,
            scale: info.scale,
        });
        Ok(())
    }

    /// A buffer of `logical` size at `scale` for output `index`, with its canvas.
    fn new_buffer(
        &self,
        make: &mut MakeCanvas<C>,
        index: usize,
        (width, height): (i32, i32),
        scale: i32,
    ) -> Result<(WlBuffer, C), WaylandError> {
        let pixels = (
            width
                .checked_mul(scale)
                .ok_or_else(|| WaylandError::Buffer {
                    width,
                    height,
                    source: std::io::Error::other("too big"),
                })?,
            height
                .checked_mul(scale)
                .ok_or_else(|| WaylandError::Buffer {
                    width,
                    height,
                    source: std::io::Error::other("too big"),
                })?,
        );
        let (memory, file, stride) = Buffer::new(pixels)?;
        let canvas = make(index, memory, pixels, scale).map_err(|reason| WaylandError::Canvas {
            output: index,
            reason,
        })?;
        let buffer = buffer::share(&self.shm, &self.queue.handle(), &file, pixels, stride);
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
            Raw::Configure {
                layer,
                serial,
                size,
            } => {
                layer.ack_configure(serial);
                if let Some(index) = self.surfaces.iter().position(|s| s.layer == layer) {
                    self.reconfigure(index, size)?;
                }
                None
            }
            Raw::Release(buffer) => {
                if let Some(surface) = self.surfaces.iter_mut().find(|s| s.buffer == buffer) {
                    surface.busy = false;
                }
                None
            }
            Raw::Enter {
                surface,
                serial,
                at: (x, y),
            } => {
                let output = self.surfaces.iter().position(|s| s.surface == surface);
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
                state,
            } => {
                self.serial = Some(serial);
                match state {
                    WEnum::Value(wl_pointer::ButtonState::Pressed) => Some(Event::Button {
                        pressed: true,
                        time,
                    }),
                    WEnum::Value(wl_pointer::ButtonState::Released) => Some(Event::Button {
                        pressed: false,
                        time,
                    }),
                    _ => None,
                }
            }
            Raw::Key { code, pressed } => Some(Event::Key { code, pressed }),
            Raw::Done { time } => {
                self.frame_pending = false;
                Some(Event::Frame { time })
            }
            Raw::NewOutput(index) => {
                if let Some(output) = self.state.outputs.get_mut(index)
                    && output.xdg.is_none()
                {
                    let qh = self.queue.handle();
                    output.xdg = Some(Xdg {
                        proxy: self.xdg_outputs.get_xdg_output(&output.wl, &qh, ()),
                        size: waysip_core::Size {
                            width: 0,
                            height: 0,
                        },
                        position: waysip_core::Position { x: 0, y: 0 },
                        name: String::new(),
                        description: String::new(),
                    });
                }
                None
            }
            Raw::OutputReady(index) => {
                let pending = self.state.outputs.get(index).and_then(|o| {
                    (!o.has_surface).then(|| o.info().map(|info| (o.wl.clone(), info)))?
                });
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

    /// After a configure: a new buffer of the configured size when the compositor has let
    /// go of the old one, then the first attach.
    fn reconfigure(
        &mut self,
        index: usize,
        (width, height): (u32, u32),
    ) -> Result<(), WaylandError> {
        if width > 0
            && height > 0
            && !self.surfaces[index].busy
            && let Some(mut make) = self.make.take()
        {
            let scale = self.surfaces[index].scale;
            let made = self.new_buffer(&mut make, index, (width as i32, height as i32), scale);
            self.make = Some(make);
            let (buffer, canvas) = made?;
            let surface = &mut self.surfaces[index];
            let old = std::mem::replace(&mut surface.buffer, buffer);
            surface.canvas = canvas;
            old.destroy();
            surface.busy = true;
            surface.inited = false;
        }
        let surface = &mut self.surfaces[index];
        if !surface.inited {
            surface.surface.attach(Some(&surface.buffer), 0, 0);
            surface.surface.commit();
            surface.inited = true;
        }
        Ok(())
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
    pub fn present(&self, index: usize, [x, y, width, height]: [i32; 4]) {
        if let Some(s) = self.surfaces.get(index) {
            s.surface.attach(Some(&s.buffer), 0, 0);
            s.surface.damage(x, y, width, height);
            s.surface.commit();
        }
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
        s.surface.frame(&self.queue.handle(), self.current);
        s.surface.commit();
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
        let cursor_surface = self.surfaces.get(self.current).map(|s| &s.cursor_surface);
        self.cursor.set(
            crosshair,
            pointer,
            serial,
            cursor_surface,
            &self.queue.handle(),
        );
    }

    fn teardown(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        for s in self.surfaces.drain(..) {
            s.layer.destroy();
            s.surface.destroy();
            s.cursor_surface.destroy();
            s.buffer.destroy();
        }
        for output in &self.state.outputs {
            if let Some(xdg) = &output.xdg {
                xdg.proxy.destroy();
            }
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
        if let Cursor::Shape(manager) = &self.cursor {
            manager.destroy();
        }
        self.layer_shell.destroy();
        self.xdg_outputs.destroy();
        // Without this the destroys could sit unsent on a connection the caller keeps,
        // and the overlay stay on screen.
        let _ = self.queue.roundtrip(&mut self.state);
    }

    /// Takes the overlay down: destroys every object it made on the connection (surfaces,
    /// buffers, xdg-outputs, the pointer and keyboard, the protocol managers) and waits for
    /// the compositor to process that, so a connection the caller keeps is left clean. The
    /// outputs and the seat stay bound.
    pub fn close(mut self) {
        self.teardown();
    }

    /// The connection.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }
}

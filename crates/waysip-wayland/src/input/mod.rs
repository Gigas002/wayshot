//! Input as plain events: the seat's pointer and keyboard, and the compositor's frame
//! callbacks.

use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use wayland_client::protocol::{
    wl_buffer, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use crate::connection::{Raw, State};
use waysip_core::OutputInfo;

/// What happened, in the order it happened. Positions are surface-local logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The pointer entered output `output`'s surface at `(x, y)`.
    Entered {
        /// The output's index in [`crate::Overlay::outputs`].
        output: usize,
        /// Across its surface.
        x: f64,
        /// Down its surface.
        y: f64,
    },
    /// The pointer moved to `(x, y)` on the surface it entered last.
    Moved {
        /// Across.
        x: f64,
        /// Down.
        y: f64,
    },
    /// A pointer button was pressed or released at `time` (ms, the compositor's clock).
    Button {
        /// Pressed, or released.
        pressed: bool,
        /// When.
        time: u32,
    },
    /// A key (evdev code) was pressed or released.
    Key {
        /// The evdev code.
        code: u32,
        /// Pressed, or released.
        pressed: bool,
    },
    /// The frame asked for ([`crate::Overlay::request_frame`]) is due: time to draw. `time`
    /// is the compositor's.
    Frame {
        /// When.
        time: u32,
    },
    /// A new output was plugged in while the overlay was shown, and now has a surface at
    /// the next index.
    OutputAdded(Box<OutputInfo>),
    /// Output `output`'s canvas is new, as the canvas maker made it: shown for the first
    /// time, or made again because its surface's size or scale changed. Draw it.
    Redraw {
        /// The output's index.
        output: usize,
    },
}

impl SeatHandler for State {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    // Capabilities are re-sent whenever a device comes or goes: get a pointer and a
    // keyboard once, and release them when the capability goes.
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Keyboard if self.keyboard.is_none() => {
                // Hand-written: smithay-client-toolkit's keyboard needs xkbcommon, and waysip
                // only needs evdev codes.
                self.keyboard = Some(seat.get_keyboard(qh, ()));
            }
            Capability::Pointer if self.pointer.is_none() => {
                self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
            }
            _ => {}
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Keyboard => {
                if let Some(keyboard) = self.keyboard.take()
                    && keyboard.version() >= 3
                {
                    keyboard.release();
                }
            }
            Capability::Pointer => {
                if let Some(pointer) = self.pointer.take()
                    && pointer.version() >= 3
                {
                    pointer.release();
                }
            }
            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_keyboard::Event::Key {
            key,
            state: key_state,
            ..
        } = event
        {
            let pressed = matches!(key_state, WEnum::Value(wl_keyboard::KeyState::Pressed));
            state.raw.push_back(Raw::Key { code: key, pressed });
        }
    }
}

impl PointerHandler for State {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let at = event.position;
            let raw = match event.kind {
                PointerEventKind::Enter { serial } => Raw::Enter {
                    surface: event.surface.clone(),
                    serial,
                    at,
                },
                PointerEventKind::Motion { .. } => Raw::Motion { at },
                PointerEventKind::Press { serial, time, .. } => Raw::Button {
                    serial,
                    time,
                    pressed: true,
                },
                PointerEventKind::Release { serial, time, .. } => Raw::Button {
                    serial,
                    time,
                    pressed: false,
                },
                _ => continue,
            };
            self.raw.push_back(raw);
        }
    }
}

impl CompositorHandler for State {
    fn frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        time: u32,
    ) {
        self.raw.push_back(Raw::Done { time });
    }

    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for State {
    fn event(
        state: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        event: wl_buffer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            state.raw.push_back(Raw::Release(buffer.clone()));
        }
    }
}

impl LayerShellHandler for State {
    // A closed surface (its output unplugged) stays in the list: indices stay put.
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {}

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        self.raw.push_back(Raw::Configure {
            surface: layer.wl_surface().clone(),
            size: configure.new_size,
        });
    }
}

//! Input as plain events: the seat's pointer and keyboard, and the compositor's frame
//! callbacks.

use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
};
use wayland_client::protocol::{
    wl_buffer, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_surface,
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle, WEnum};

use crate::connection::{Raw, State};
use crate::outputs::OutputInfo;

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
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            // Capabilities are re-sent whenever a device comes or goes: get a pointer and a
            // keyboard once, and release them when the capability goes.
            let has_keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
            if has_keyboard && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            } else if !has_keyboard
                && let Some(keyboard) = state.keyboard.take()
                && keyboard.version() >= 3
            {
                keyboard.release();
            }
            let has_pointer = capabilities.contains(wl_seat::Capability::Pointer);
            if has_pointer && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            } else if !has_pointer
                && let Some(pointer) = state.pointer.take()
                && pointer.version() >= 3
            {
                pointer.release();
            }
        }
    }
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

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let raw = match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => Raw::Enter {
                surface,
                serial,
                at: (surface_x, surface_y),
            },
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => Raw::Motion {
                at: (surface_x, surface_y),
            },
            wl_pointer::Event::Button {
                serial,
                time,
                state: button_state,
                ..
            } => Raw::Button {
                serial,
                time,
                state: button_state,
            },
            _ => return,
        };
        state.raw.push_back(raw);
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

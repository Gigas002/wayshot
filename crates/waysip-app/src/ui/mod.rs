//! The loop: events from the compositor go to the selector's selection; frames draw what
//! every output shows. The compositor is a port ([`Port`]), so the loop runs against a
//! fake in tests.

use waysip_gui_ui::Canvas;
use waysip_wayland::{Event, Image, Overlay, Scene};

use crate::WaySipError;
use crate::screens::selector::Selector;
use crate::screens::selector::view;
use crate::screens::selector::view_model::OutputView;

#[cfg(test)]
mod tests;

/// What the loop needs of the compositor.
pub(crate) trait Port {
    /// The next event, waiting for one.
    fn next_event(&mut self) -> Result<Event, WaySipError>;
    /// The next event of the batch the last one came in, without waiting.
    fn next_queued(&mut self) -> Result<Option<Event>, WaySipError>;
    /// Asks for a frame, unless one is coming.
    fn request_frame(&mut self);
    /// Shows the crosshair or the default cursor.
    fn set_crosshair(&mut self, crosshair: bool);
    /// Whether output `output` has shown its first buffer.
    fn is_inited(&self, output: usize) -> bool;
    /// The label's size on output `output`.
    fn measure_label(&self, output: usize, text: &str) -> (i32, i32);
    /// Draws `view` on output `output` and shows it.
    fn draw(&mut self, output: usize, view: &OutputView) -> Result<(), WaySipError>;
}

impl Port for Overlay<Canvas> {
    fn next_event(&mut self) -> Result<Event, WaySipError> {
        Ok(Overlay::next_event(self)?)
    }

    fn next_queued(&mut self) -> Result<Option<Event>, WaySipError> {
        Ok(Overlay::next_queued(self)?)
    }

    fn request_frame(&mut self) {
        Overlay::request_frame(self);
    }

    fn set_crosshair(&mut self, crosshair: bool) {
        Overlay::set_crosshair(self, crosshair);
    }

    fn is_inited(&self, output: usize) -> bool {
        Overlay::is_inited(self, output)
    }

    fn measure_label(&self, output: usize, text: &str) -> (i32, i32) {
        self.canvas(output)
            .map_or((0, 0), |c| c.measure_label(text))
    }

    fn draw(&mut self, output: usize, view: &OutputView) -> Result<(), WaySipError> {
        let Some(canvas) = self.canvas(output) else {
            return Ok(());
        };
        match view {
            OutputView::Panel { size, .. } => {
                view::draw_panel(canvas, view)?;
                self.present(output, [0, 0, size.0, size.1]);
            }
            OutputView::Frame { .. } => {
                let solids = view::solids(view, canvas.style());
                let sprites = view::sprites(view, canvas.style(), canvas.scale())?;
                let images = sprites
                    .iter()
                    .map(|(sprite, at)| Image {
                        at: *at,
                        size: sprite.size,
                        pixels: sprite.pixels,
                        data: &sprite.data,
                    })
                    .collect();
                self.present_scene(output, &Scene { solids, images })?;
            }
        }
        Ok(())
    }
}

/// Runs the selection until it ends, then handles the rest of the batch the last event
/// came in: a drag across outputs keeps the pointer on the surface it began on until the
/// release, and the enter on the other output comes with it.
pub(crate) fn run(port: &mut impl Port, selector: &mut Selector) -> Result<(), WaySipError> {
    while selector.selection.running() {
        let event = port.next_event()?;
        handle(port, selector, event)?;
    }
    while let Some(event) = port.next_queued()? {
        handle(port, selector, event)?;
    }
    Ok(())
}

/// What `event` does.
fn handle(port: &mut impl Port, selector: &mut Selector, event: Event) -> Result<(), WaySipError> {
    match event {
        Event::Entered { output, x, y } => {
            let at = selector.global(output, (x, y));
            selector.selection.pointer_entered(output, at);
            port.set_crosshair(selector.selection.wants_crosshair());
            port.request_frame();
        }
        Event::Moved { x, y } => {
            let at = selector.global(selector.selection.output(), (x, y));
            // The cursor follows the pointer before the move drags the rectangle.
            port.set_crosshair(selector.selection.wants_crosshair_at(at));
            if selector.selection.pointer_moved(at) {
                port.request_frame();
            }
        }
        Event::Button { pressed, time } => {
            if pressed {
                selector.selection.button_pressed(time);
            } else {
                selector.selection.button_released(time);
            }
            port.request_frame();
        }
        Event::Key { code, pressed } => selector.selection.key(code, pressed),
        Event::Frame { .. } => {
            let views = selector.frame(
                |output| port.is_inited(output),
                |output, text| port.measure_label(output, text),
            );
            for (output, view) in &views {
                port.draw(*output, view)?;
            }
        }
        Event::OutputAdded(output) => {
            selector.add_output(*output);
            port.request_frame();
        }
        Event::Redraw { .. } => {
            port.request_frame();
        }
    }
    Ok(())
}

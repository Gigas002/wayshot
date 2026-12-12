//! A fake compositor for the loop's tests: scripted events in, what is drawn and asked for
//! out.

use std::collections::VecDeque;

use waysip_core::{Position, ScreenInfo, Size};
use waysip_wayland::{Event, OutputInfo};

use crate::WaySipError;
use crate::screens::selector::view_model::OutputView;
use crate::ui::Port;

/// Plays batches of events, records the rest. Every output has shown its first buffer; a
/// label is 8 px a character and 12 px high.
#[derive(Debug, Default)]
pub(crate) struct FakePort {
    batches: VecDeque<VecDeque<Event>>,
    frame_pending: bool,
    /// Every draw, in order.
    pub draws: Vec<(usize, OutputView)>,
    /// How many frames were asked for.
    pub frames: usize,
    /// Every cursor set.
    pub cursors: Vec<bool>,
}

impl FakePort {
    /// Each event a batch of its own.
    pub fn new(events: impl IntoIterator<Item = Event>) -> Self {
        Self::batches(events.into_iter().map(|e| vec![e]))
    }

    /// These batches.
    pub fn batches(batches: impl IntoIterator<Item = Vec<Event>>) -> Self {
        Self {
            batches: batches.into_iter().map(VecDeque::from).collect(),
            ..Self::default()
        }
    }

    fn take(&mut self, event: Option<Event>) -> Option<Event> {
        if let Some(Event::Frame { .. }) = event {
            self.frame_pending = false;
        }
        event
    }

    /// The draws since the last call.
    pub fn take_draws(&mut self) -> Vec<(usize, OutputView)> {
        std::mem::take(&mut self.draws)
    }
}

impl Port for FakePort {
    fn next_event(&mut self) -> Result<Event, WaySipError> {
        while self.batches.front().is_some_and(VecDeque::is_empty) {
            self.batches.pop_front();
        }
        let event = self.batches.front_mut().and_then(VecDeque::pop_front);
        Ok(self.take(event).expect("the script ended while selecting"))
    }

    fn next_queued(&mut self) -> Result<Option<Event>, WaySipError> {
        let event = self.batches.front_mut().and_then(VecDeque::pop_front);
        Ok(self.take(event))
    }

    fn request_frame(&mut self) {
        if !self.frame_pending {
            self.frame_pending = true;
            self.frames += 1;
        }
    }

    fn set_crosshair(&mut self, crosshair: bool) {
        self.cursors.push(crosshair);
    }

    fn is_inited(&self, _: usize) -> bool {
        true
    }

    fn measure_label(&self, _: usize, text: &str) -> (i32, i32) {
        (text.chars().count() as i32 * 8, 12)
    }

    fn draw(&mut self, output: usize, view: &OutputView) -> Result<(), WaySipError> {
        self.draws.push((output, view.clone()));
        Ok(())
    }
}

/// An output named `name` at `(x, y)`, `width` by `height` logical pixels at `scale`.
pub(crate) fn output(
    name: &str,
    (x, y): (i32, i32),
    (width, height): (i32, i32),
    scale: i32,
) -> OutputInfo {
    OutputInfo {
        screen: ScreenInfo {
            position: Position { x, y },
            screen_size: Size { width, height },
            output_size: Size {
                width: width * scale,
                height: height * scale,
            },
            name: name.to_string(),
            description: format!("{name} monitor"),
        },
        scale,
        logical_name: name.to_string(),
        logical_description: format!("{name} monitor"),
    }
}

/// Two outputs: A, 1280 x 720 at the origin; B, 640 x 360 at scale 2 to its right.
pub(crate) fn two_outputs() -> Vec<OutputInfo> {
    vec![
        output("A", (0, 0), (1280, 720), 1),
        output("B", (1280, 0), (640, 360), 2),
    ]
}

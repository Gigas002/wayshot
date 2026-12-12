//! The selector: on every output at once, from the start until a selection or Esc. Its
//! state is the selection (waysip-core's rules).

pub(crate) mod view;
pub(crate) mod view_model;

use waysip_core::{AreaInfo, Position, Selection, SelectionType};
use waysip_wayland::OutputInfo;

use view_model::OutputView;

#[cfg(test)]
mod tests;

/// The selector's state.
#[derive(Debug)]
pub(crate) struct Selector {
    /// What input has selected so far.
    pub selection: Selection,
    outputs: Vec<OutputInfo>,
}

impl Selector {
    pub fn new(selection: Selection, outputs: Vec<OutputInfo>) -> Self {
        Self { selection, outputs }
    }

    /// Adds a hot-plugged output at the end of the overlay's order.
    pub fn add_output(&mut self, output: OutputInfo) {
        self.selection.add_output(output.clone());
        self.outputs.push(output);
    }

    /// `(x, y)` on output `output`'s surface, in the layout.
    pub fn global(&self, output: usize, (x, y): (f64, f64)) -> Position<f64> {
        let origin = self
            .outputs
            .get(output)
            .map_or(Position { x: 0, y: 0 }, OutputInfo::logical_position);
        Position {
            x: x + f64::from(origin.x),
            y: y + f64::from(origin.y),
        }
    }

    /// What was selected.
    pub fn area_info(&self) -> Option<AreaInfo> {
        self.selection.area_info()
    }

    /// What every output shows this frame, in the order to draw them: the output panels
    /// (`-o`, `-i`, and `-d -o` before a press) on the outputs that have shown their first
    /// buffer, the selection on every output once it has a start corner, or before that
    /// the backdrop alone on the outputs that have shown their first buffer. `measure`
    /// sizes the label on an output.
    pub fn frame(
        &mut self,
        inited: impl Fn(usize) -> bool,
        mut measure: impl FnMut(usize, &str) -> (i32, i32),
    ) -> Vec<(usize, OutputView)> {
        let sel = &self.selection;
        let mut views = Vec::new();
        let panels = sel.kind() == SelectionType::Screen
            || sel.effective_kind() == SelectionType::Screen
            || (sel.kind() == SelectionType::DimensionsOrOutput && sel.start().is_none());
        if panels {
            for (index, output) in self.outputs.iter().enumerate() {
                if inited(index) {
                    views.push((index, view_model::panel(output, index == sel.output())));
                }
            }
        } else if let Some(start) = sel.start() {
            let end = sel.end().unwrap_or(start);
            let label = sel.kind() == SelectionType::Area
                || sel.effective_kind() == SelectionType::Area
                || sel.kind() == SelectionType::DimensionsOrOutput;
            let area = view_model::Area {
                start,
                end,
                boxes: sel.boxes().unwrap_or_default(),
                label,
                handles: sel.editing(),
            };
            for (index, output) in self.outputs.iter().enumerate() {
                let view = view_model::frame(output, &area, |text| measure(index, text));
                views.push((index, view));
            }
        } else {
            for (index, output) in self.outputs.iter().enumerate() {
                if inited(index) {
                    views.push((index, view_model::backdrop(output)));
                }
            }
        }
        views
    }
}

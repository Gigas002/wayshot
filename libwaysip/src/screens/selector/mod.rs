//! The selector: on every output at once, from the start until a selection or Esc. Its
//! state is the selection (waysip-core's rules) and what each output's last frame painted,
//! so the next one repaints it.

pub(crate) mod view;
pub(crate) mod view_model;

use waysip_core::{AreaInfo, Position, Selection, SelectionType, Style};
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
    style: Style,
    /// Per output, what its last frame painted (`[x1, y1, x2, y2]`, surface coordinates).
    regions: Vec<Option<[f64; 4]>>,
    /// Whether the last frame had a start corner: the first frame with one repaints all.
    drawn_with_start: bool,
}

impl Selector {
    pub fn new(selection: Selection, outputs: Vec<OutputInfo>, style: Style) -> Self {
        Self {
            selection,
            regions: vec![None; outputs.len()],
            outputs,
            style,
            drawn_with_start: false,
        }
    }

    /// `(x, y)` on output `output`'s surface, in the layout.
    pub fn global(&self, output: usize, (x, y): (f64, f64)) -> Position<f64> {
        let origin = self
            .outputs
            .get(output)
            .map_or(Position { x: 0, y: 0 }, |o| o.screen.position);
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
    /// buffer, or the selection on every output once it has a start corner. `measure`
    /// sizes the label on an output.
    pub fn frame(
        &mut self,
        inited: impl Fn(usize) -> bool,
        mut measure: impl FnMut(usize, &str) -> (i32, i32),
    ) -> Vec<(usize, OutputView)> {
        let sel = &self.selection;
        let redraw_all = sel.start().is_some() && !self.drawn_with_start;
        let mut views = Vec::new();
        let panels = sel.kind() == SelectionType::Screen
            || sel.effective_kind() == SelectionType::Screen
            || (sel.kind() == SelectionType::DimensionsOrOutput && sel.start().is_none());
        if panels {
            // Every panel says the last output's name and description: the drawing before
            // this crate's split did (docs/PLAN.md, 1.6.1).
            if let Some(named) = self.outputs.last() {
                for (index, output) in self.outputs.iter().enumerate() {
                    if inited(index) {
                        let selected = index == sel.output();
                        views.push((index, view_model::panel(output, selected, named)));
                    }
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
                redraw_all,
            };
            for (index, output) in self.outputs.iter().enumerate() {
                let (view, region) =
                    view_model::frame(output, &area, &self.style, self.regions[index], |text| {
                        measure(index, text)
                    });
                self.regions[index] = Some(region);
                views.push((index, view));
            }
        }
        self.drawn_with_start = sel.start().is_some();
        views
    }
}

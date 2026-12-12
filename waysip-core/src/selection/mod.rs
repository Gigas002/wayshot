//! The selection: what pointer and key events do in each mode, and what is selected at the
//! end. Positions are global logical pixels of the output layout; times are the
//! compositor's event times in milliseconds.

use crate::geometry::{BoxInfo, Position, Size};
use crate::output::ScreenInfo;

#[cfg(test)]
mod tests;

/// What the user selects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SelectionType {
    /// An area, dragged.
    #[default]
    Area,
    /// A point, clicked.
    Point,
    /// An output, clicked.
    Screen,
    /// One of the predefined boxes, clicked.
    PredefinedBoxes,
    /// A click selects an output, a drag an area.
    DimensionsOrOutput,
}

/// The evdev key code of Enter, which confirms an edited selection by default.
pub const DEFAULT_CONFIRM_KEY: u32 = 28;

/// The evdev key code of Esc, which cancels.
pub const KEY_ESC: u32 = 1;

/// How close to a corner a press grabs its handle, in logical pixels.
const HANDLE_HIT_RADIUS: f64 = 14.0;

/// In `DimensionsOrOutput`, a press and release closer than this in time ...
const CLICK_MAX_MS: u32 = 250;
/// ... and in distance (logical pixels) is a click.
const CLICK_MAX_DISTANCE: f64 = 5.0;

/// One of the four corner handles of the selection rectangle, named by which of the
/// start and end corners' coordinates it moves, so a drag keeps working when the
/// rectangle flips.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corner {
    /// The start corner.
    Start,
    /// The end corner.
    End,
    /// The end's x and the start's y.
    EndXStartY,
    /// The start's x and the end's y.
    StartXEndY,
}

/// What a drag while editing moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragTarget {
    /// One corner handle.
    Corner(Corner),
    /// The whole rectangle, from inside it.
    Body,
}

/// Where a whole-rectangle drag started, so the rectangle moves by the pointer's
/// distance from there without drifting.
#[derive(Debug, Clone, Copy)]
struct MoveAnchor {
    grab: Position<f64>,
    start: Position<f64>,
    end: Position<f64>,
}

/// What was selected: two corners, the output it ended on, and in `DimensionsOrOutput`
/// which of the two it became.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaInfo {
    /// The selection's corners, in the order they were set.
    pub box_info: BoxInfo,
    /// The output the pointer was on at the end.
    pub screen_info: ScreenInfo,
    /// For `DimensionsOrOutput`: `Screen` after a click, `Area` after a drag.
    pub effective_selection_type: Option<SelectionType>,
    /// The compositor's frame times while selecting (the `benchmark` feature).
    #[cfg(feature = "benchmark")]
    pub timestamps_total: Vec<u32>,
}

impl AreaInfo {
    /// The width, unsigned, as a float.
    pub fn width_f64(&self) -> f64 {
        (self.box_info.end_x - self.box_info.start_x).abs()
    }

    /// The height, unsigned, as a float.
    pub fn height_f64(&self) -> f64 {
        (self.box_info.end_y - self.box_info.start_y).abs()
    }

    /// The width, truncated.
    pub fn width(&self) -> i32 {
        self.width_f64() as i32
    }

    /// The height, truncated.
    pub fn height(&self) -> i32 {
        self.height_f64() as i32
    }

    /// The size, truncated.
    pub fn size(&self) -> Size {
        Size {
            width: self.width(),
            height: self.height(),
        }
    }

    /// The size as floats.
    pub fn size_f(&self) -> Size<f64> {
        Size {
            width: self.width_f64(),
            height: self.height_f64(),
        }
    }

    /// The top-left corner, truncated.
    pub fn left_top_point(&self) -> Position {
        Position {
            x: self.box_info.start_x.min(self.box_info.end_x) as i32,
            y: self.box_info.start_y.min(self.box_info.end_y) as i32,
        }
    }

    /// The output it ended on.
    pub fn selected_screen_info(&self) -> &ScreenInfo {
        &self.screen_info
    }
}

/// A selection in progress, fed pointer and key events.
///
/// Each event method returns whether what is shown changed (a redraw is due). The
/// selection runs until [`Selection::running`] is false: then [`Selection::area_info`]
/// says what was selected, or `None` after Esc.
#[derive(Debug, Clone)]
pub struct Selection {
    kind: SelectionType,
    effective: Option<SelectionType>,
    outputs: Vec<ScreenInfo>,
    output: usize,
    current: Position<f64>,
    start: Option<Position<f64>>,
    end: Option<Position<f64>>,
    boxes: Option<Vec<BoxInfo>>,
    aspect_ratio: Option<(f64, f64)>,
    press_time: Option<u32>,
    edit_enabled: bool,
    confirm_key: u32,
    editing: bool,
    active: Option<DragTarget>,
    anchor: Option<MoveAnchor>,
    running: bool,
    #[cfg(feature = "benchmark")]
    bench: bool,
    #[cfg(feature = "benchmark")]
    timestamps: Vec<u32>,
}

impl Selection {
    /// A selection of `kind` over `outputs` (in the order the overlay's surfaces are).
    pub fn new(kind: SelectionType, outputs: Vec<ScreenInfo>) -> Self {
        Self {
            kind,
            effective: None,
            outputs,
            output: 0,
            current: Position { x: 0.0, y: 0.0 },
            start: None,
            end: None,
            boxes: None,
            aspect_ratio: None,
            press_time: None,
            edit_enabled: false,
            confirm_key: DEFAULT_CONFIRM_KEY,
            editing: false,
            active: None,
            anchor: None,
            running: true,
            #[cfg(feature = "benchmark")]
            bench: false,
            #[cfg(feature = "benchmark")]
            timestamps: Vec::new(),
        }
    }

    /// The boxes `PredefinedBoxes` picks from.
    pub fn with_boxes(mut self, boxes: Vec<BoxInfo>) -> Self {
        self.boxes = Some(boxes);
        self
    }

    /// Keeps dragged areas at `width:height`.
    pub fn with_aspect_ratio(mut self, ratio: Option<(f64, f64)>) -> Self {
        self.aspect_ratio = ratio;
        self
    }

    /// After the drag, the corners can be edited until `confirm_key` (an evdev code;
    /// Enter by default) is pressed.
    pub fn with_editing(mut self, enabled: bool, confirm_key: Option<u32>) -> Self {
        self.edit_enabled = enabled;
        if let Some(key) = confirm_key {
            self.confirm_key = key;
        }
        self
    }

    /// Records frame times, restarting at each press of a drag (the `benchmark` feature).
    #[cfg(feature = "benchmark")]
    pub fn with_bench(mut self, bench: bool) -> Self {
        self.bench = bench;
        self
    }

    /// The mode asked for.
    pub fn kind(&self) -> SelectionType {
        self.kind
    }

    /// The mode in effect: in `DimensionsOrOutput`, what the click or drag made it.
    pub fn effective_kind(&self) -> SelectionType {
        self.effective.unwrap_or(self.kind)
    }

    /// The outputs, in the overlay's order.
    pub fn outputs(&self) -> &[ScreenInfo] {
        &self.outputs
    }

    /// Adds a newly plugged-in output at the end of the overlay's order.
    pub fn add_output(&mut self, output: ScreenInfo) {
        self.outputs.push(output);
    }

    /// The index of the output the pointer is on.
    pub fn output(&self) -> usize {
        self.output
    }

    /// Where the pointer is.
    pub fn pointer(&self) -> Position<f64> {
        self.current
    }

    /// The first corner, once set.
    pub fn start(&self) -> Option<Position<f64>> {
        self.start
    }

    /// The second corner, once set.
    pub fn end(&self) -> Option<Position<f64>> {
        self.end
    }

    /// The predefined boxes.
    pub fn boxes(&self) -> Option<&[BoxInfo]> {
        self.boxes.as_deref()
    }

    /// Whether the corners are being edited (after the drag, with editing enabled).
    pub fn editing(&self) -> bool {
        self.editing
    }

    /// Whether the selection is still going.
    pub fn running(&self) -> bool {
        self.running
    }

    /// Whether the pointer should be a crosshair: while selecting, and while editing over
    /// a handle or the rectangle, or dragging one.
    pub fn wants_crosshair(&self) -> bool {
        self.wants_crosshair_at(self.current)
    }

    /// Whether the pointer should be a crosshair at `pos`, over the rectangle as it is now
    /// (the cursor changes before a move drags the rectangle along).
    pub fn wants_crosshair_at(&self, pos: Position<f64>) -> bool {
        !self.editing || self.active.is_some() || self.hit_test(pos).is_some()
    }

    fn is(&self, kind: SelectionType) -> bool {
        self.kind == kind
    }

    /// The pointer entered output `output` at `at`.
    pub fn pointer_entered(&mut self, output: usize, at: Position<f64>) -> bool {
        self.output = output;
        self.current = at;
        // The pointer can already be over a box when the overlay maps (or come back onto
        // it): a click without moving must pick it.
        if self.is(SelectionType::PredefinedBoxes) {
            self.snap_to_box();
        }
        true
    }

    /// The pointer moved to `at`, on the output it entered last.
    pub fn pointer_moved(&mut self, at: Position<f64>) -> bool {
        self.current = at;
        if self.editing {
            if self.active.is_some() {
                self.apply_drag();
                return true;
            }
            return false;
        }
        self.end = None;
        // An area shows its end corner under the pointer even before the press.
        if self.is(SelectionType::Area) || self.is(SelectionType::DimensionsOrOutput) {
            self.end = Some(self.area_end_for(self.current));
            true
        } else if self.is(SelectionType::PredefinedBoxes) {
            self.snap_to_box();
            true
        } else {
            false
        }
    }

    /// A button was pressed at `time`.
    pub fn button_pressed(&mut self, time: u32) -> bool {
        if self.editing {
            self.active = self.hit_test(self.current);
            if self.active == Some(DragTarget::Body)
                && let (Some(start), Some(end)) = (self.start, self.end)
            {
                self.anchor = Some(MoveAnchor {
                    grab: self.current,
                    start,
                    end,
                });
            }
            return true;
        }
        if self.is(SelectionType::DimensionsOrOutput) {
            self.press_time = Some(time);
        }
        #[cfg(feature = "benchmark")]
        if self.bench
            && (self.is(SelectionType::Area) || self.is(SelectionType::DimensionsOrOutput))
        {
            self.timestamps.clear();
        }
        if !self.is(SelectionType::PredefinedBoxes) {
            self.start = Some(self.current);
        }
        if matches!(self.kind, SelectionType::Point | SelectionType::Screen) {
            self.end = Some(self.current);
            self.running = false;
        }
        true
    }

    /// A button was released at `time`.
    pub fn button_released(&mut self, time: u32) -> bool {
        if self.editing {
            self.active = None;
            self.anchor = None;
            return true;
        }
        match self.kind {
            SelectionType::DimensionsOrOutput => {
                // Without a press seen (it came before the overlay), a click.
                let click = self.press_time.is_none_or(|pressed| {
                    let quick = time.wrapping_sub(pressed) < CLICK_MAX_MS;
                    let still = self.start.is_none_or(|start| {
                        let (dx, dy) = (self.current.x - start.x, self.current.y - start.y);
                        (dx * dx + dy * dy).sqrt() < CLICK_MAX_DISTANCE
                    });
                    quick && still
                });
                if click {
                    // A click: the output under the pointer.
                    self.effective = Some(SelectionType::Screen);
                    if let Some(screen) = self.outputs.get(self.output) {
                        let (pos, size) = (screen.position, screen.screen_size);
                        self.start = Some(Position {
                            x: f64::from(pos.x),
                            y: f64::from(pos.y),
                        });
                        self.end = Some(Position {
                            x: f64::from(pos.x + size.width),
                            y: f64::from(pos.y + size.height),
                        });
                    }
                } else {
                    self.effective = Some(SelectionType::Area);
                    self.end = Some(self.area_end_for(self.current));
                }
                self.finish_or_edit();
            }
            SelectionType::Area => {
                // The motion already applied any aspect ratio; the release keeps it.
                self.end = Some(self.area_end_for(self.current));
                self.finish_or_edit();
            }
            SelectionType::PredefinedBoxes => self.running = false,
            SelectionType::Point | SelectionType::Screen => {
                self.end = Some(self.current);
                self.finish_or_edit();
            }
        }
        true
    }

    /// A key with this evdev code was pressed (`pressed`) or released.
    pub fn key(&mut self, code: u32, pressed: bool) {
        if !pressed {
            return;
        }
        if code == KEY_ESC {
            // Cancel, dropping whatever was selected so far.
            self.start = None;
            self.end = None;
            self.running = false;
        } else if self.editing && code == self.confirm_key {
            self.running = false;
        }
    }

    /// The compositor showed a frame at `time` (the `benchmark` feature records it).
    #[cfg(feature = "benchmark")]
    pub fn frame_shown(&mut self, time: u32) {
        if self.bench && self.timestamps.last() != Some(&time) {
            self.timestamps.push(time);
        }
    }

    /// What was selected, once both corners are set.
    pub fn area_info(&self) -> Option<AreaInfo> {
        let (start, end) = (self.start?, self.end?);
        Some(AreaInfo {
            box_info: BoxInfo {
                start_x: start.x,
                start_y: start.y,
                end_x: end.x,
                end_y: end.y,
            },
            screen_info: self.outputs.get(self.output)?.clone(),
            effective_selection_type: self.effective,
            #[cfg(feature = "benchmark")]
            timestamps_total: self.timestamps.clone(),
        })
    }

    /// The four corners, with the handle each is.
    pub fn corners(&self) -> Option<[(Corner, Position<f64>); 4]> {
        let (start, end) = (self.start?, self.end?);
        Some([
            (Corner::Start, start),
            (Corner::End, end),
            (
                Corner::EndXStartY,
                Position {
                    x: end.x,
                    y: start.y,
                },
            ),
            (
                Corner::StartXEndY,
                Position {
                    x: start.x,
                    y: end.y,
                },
            ),
        ])
    }

    /// The corner handle within reach of `pos`, the nearest if several are.
    pub fn hit_test_handle(&self, pos: Position<f64>) -> Option<Corner> {
        self.corners()?
            .into_iter()
            .map(|(corner, at)| (corner, (at.x - pos.x).hypot(at.y - pos.y)))
            .filter(|(_, distance)| *distance <= HANDLE_HIT_RADIUS)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(corner, _)| corner)
    }

    /// What a press at `pos` would drag: a handle within reach, else the rectangle from
    /// inside it.
    pub fn hit_test(&self, pos: Position<f64>) -> Option<DragTarget> {
        self.hit_test_handle(pos)
            .map(DragTarget::Corner)
            .or_else(|| self.contains(pos).then_some(DragTarget::Body))
    }

    fn contains(&self, pos: Position<f64>) -> bool {
        let (Some(start), Some(end)) = (self.start, self.end) else {
            return false;
        };
        let (x1, x2) = (start.x.min(end.x), start.x.max(end.x));
        let (y1, y2) = (start.y.min(end.y), start.y.max(end.y));
        pos.x >= x1 && pos.x <= x2 && pos.y >= y1 && pos.y <= y2
    }

    fn apply_drag(&mut self) {
        let pos = self.current;
        match self.active {
            None => {}
            Some(DragTarget::Corner(Corner::Start)) => {
                let pos = match self.end {
                    Some(anchor) => self.constrain_from(anchor, pos),
                    None => pos,
                };
                self.start = Some(pos);
            }
            Some(DragTarget::Corner(Corner::End)) => {
                let pos = match self.start {
                    Some(anchor) => self.constrain_from(anchor, pos),
                    None => pos,
                };
                self.end = Some(pos);
            }
            Some(DragTarget::Corner(Corner::EndXStartY)) => {
                let pos = match (self.start, self.end) {
                    (Some(start), Some(end)) => self.constrain_from(
                        Position {
                            x: start.x,
                            y: end.y,
                        },
                        pos,
                    ),
                    _ => pos,
                };
                if let Some(end) = self.end.as_mut() {
                    end.x = pos.x;
                }
                if let Some(start) = self.start.as_mut() {
                    start.y = pos.y;
                }
            }
            Some(DragTarget::Corner(Corner::StartXEndY)) => {
                let pos = match (self.start, self.end) {
                    (Some(start), Some(end)) => self.constrain_from(
                        Position {
                            x: end.x,
                            y: start.y,
                        },
                        pos,
                    ),
                    _ => pos,
                };
                if let Some(start) = self.start.as_mut() {
                    start.x = pos.x;
                }
                if let Some(end) = self.end.as_mut() {
                    end.y = pos.y;
                }
            }
            Some(DragTarget::Body) => {
                let Some(anchor) = self.anchor else {
                    return;
                };
                let (dx, dy) = (pos.x - anchor.grab.x, pos.y - anchor.grab.y);
                self.start = Some(Position {
                    x: anchor.start.x + dx,
                    y: anchor.start.y + dy,
                });
                self.end = Some(Position {
                    x: anchor.end.x + dx,
                    y: anchor.end.y + dy,
                });
            }
        }
    }

    fn constrain_from(&self, anchor: Position<f64>, pos: Position<f64>) -> Position<f64> {
        let Some((ratio_w, ratio_h)) = self.aspect_ratio else {
            return pos;
        };
        let (dx, dy) = (pos.x - anchor.x, pos.y - anchor.y);
        let (w, h) = (dx.abs(), dy.abs());
        let (w, h) = if ratio_w * h > w * ratio_h {
            (h * ratio_w / ratio_h, h)
        } else {
            (w, w * ratio_h / ratio_w)
        };
        Position {
            x: anchor.x + w.copysign(dx),
            y: anchor.y + h.copysign(dy),
        }
    }

    /// Where the end corner of an area goes for a pointer at `pos`: `pos` itself, or, with
    /// an aspect ratio, the smallest box of that ratio from the start corner that reaches
    /// the pointer, growing in the direction of the drag.
    pub fn area_end_for(&self, pos: Position<f64>) -> Position<f64> {
        let start = self.start.unwrap_or(pos);
        self.constrain_from(start, pos)
    }

    /// Selects the predefined box under the pointer, or clears the end corner when there
    /// is none (a click there cancels).
    fn snap_to_box(&mut self) {
        let pos = self.current;
        let hit = self
            .boxes
            .as_ref()
            .and_then(|boxes| boxes.iter().copied().find(|b| b.contains(pos)));
        self.end = None;
        if let Some(b) = hit {
            self.start = Some(Position {
                x: b.start_x,
                y: b.start_y,
            });
            self.end = Some(Position {
                x: b.end_x,
                y: b.end_y,
            });
        }
    }

    fn finish_or_edit(&mut self) {
        if self.edit_enabled && self.effective_kind() == SelectionType::Area {
            self.editing = true;
        } else {
            self.running = false;
        }
    }
}

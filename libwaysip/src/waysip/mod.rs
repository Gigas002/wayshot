//! [`WaySip`]: the builder, and running a selection with it.

use std::fmt;

use waysip_core::{AreaInfo, BoxInfo, Color, Image, Selection, SelectionType, Style};
use waysip_gui_ui::Canvas;
use waysip_wayland::{Connection, Overlay};

use crate::WaySipError;
use crate::screens::selector::Selector;

#[cfg(test)]
mod tests;

/// Gives an output's frozen backdrop, by the output's name (`"DP-1"`): a screenshot taken
/// before the overlay shows, so the desktop looks still while selecting. `None` shows the
/// live desktop on that output.
pub type BackgroundProvider = Box<dyn Fn(&str) -> Option<Image>>;

/// A selection to run: what to select and how it looks.
#[derive(Default)]
pub struct WaySip {
    conn: Option<Connection>,
    selection_type: SelectionType,
    style: Style,
    predefined_boxes: Option<Vec<BoxInfo>>,
    aspect_ratio: Option<(f64, f64)>,
    #[cfg(feature = "benchmark")]
    bench: bool,
    background_provider: Option<BackgroundProvider>,
    edit_selection: bool,
    confirm_key: Option<u32>,
}

impl fmt::Debug for WaySip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("WaySip");
        debug
            .field("conn", &self.conn)
            .field("selection_type", &self.selection_type)
            .field("style", &self.style)
            .field("predefined_boxes", &self.predefined_boxes)
            .field("aspect_ratio", &self.aspect_ratio);
        #[cfg(feature = "benchmark")]
        debug.field("bench", &self.bench);
        debug
            .field("background_provider", &self.background_provider.is_some())
            .field("edit_selection", &self.edit_selection)
            .field("confirm_key", &self.confirm_key)
            .finish()
    }
}

impl WaySip {
    /// An area selection in the default style, on the compositor `WAYLAND_DISPLAY` names.
    pub fn new() -> Self {
        Self::default()
    }

    /// Uses this connection instead of connecting. It is left as found, the overlay gone,
    /// when the selection ends.
    pub fn with_connection(mut self, conn: Connection) -> Self {
        self.conn = Some(conn);
        self
    }

    /// What to select.
    pub fn with_selection_type(mut self, selection_type: SelectionType) -> Self {
        self.selection_type = selection_type;
        self
    }

    /// The dimmed backdrop's colour.
    pub fn with_background_color(mut self, color: Color) -> Self {
        self.style.background_color = color;
        self
    }

    /// The selection's fill.
    pub fn with_foreground_color(mut self, color: Color) -> Self {
        self.style.foreground_color = color;
        self
    }

    /// The selection's border and the label's text.
    pub fn with_border_text_color(mut self, color: Color) -> Self {
        self.style.border_text_color = color;
        self
    }

    /// The predefined boxes' fill.
    pub fn with_box_color(mut self, color: Color) -> Self {
        self.style.box_color = color;
        self
    }

    /// The selection border's width, in logical pixels.
    pub fn with_border_weight(mut self, border_weight: f64) -> Self {
        self.style.border_weight = border_weight;
        self
    }

    /// The label's size, in points.
    pub fn with_font_size(mut self, font_size: i32) -> Self {
        self.style.font_size = font_size;
        self
    }

    /// The label's font family.
    pub fn with_font_name(mut self, font_name: String) -> Self {
        self.style.font_name = font_name;
        self
    }

    /// The boxes `SelectionType::PredefinedBoxes` picks from.
    pub fn with_predefined_boxes(mut self, boxes: Vec<BoxInfo>) -> Self {
        self.predefined_boxes = Some(boxes);
        self
    }

    /// Keeps dragged areas at `width:height`.
    pub fn with_aspect_ratio(mut self, width: f64, height: f64) -> Self {
        self.aspect_ratio = Some((width, height));
        self
    }

    /// Edit the selection before confirming: after an area's drag, four corner handles
    /// appear and the rectangle can be moved, until the confirm key
    /// ([`WaySip::with_confirm_key`], Enter by default).
    pub fn with_edit_selection(mut self) -> Self {
        self.edit_selection = true;
        self
    }

    /// The key (a Linux evdev code) that confirms an edited selection; Enter by default.
    /// Only with [`WaySip::with_edit_selection`].
    pub fn with_confirm_key(mut self, key: u32) -> Self {
        self.confirm_key = Some(key);
        self
    }

    /// Records the compositor's frame times in `AreaInfo::timestamps_total`.
    #[cfg(feature = "benchmark")]
    pub fn with_bench(mut self) -> Self {
        self.bench = true;
        self
    }

    /// Shows each output's frozen backdrop from `provider`, called once per output with
    /// its name.
    pub fn with_background_provider<F>(mut self, provider: F) -> Self
    where
        F: Fn(&str) -> Option<Image> + 'static,
    {
        self.background_provider = Some(Box::new(provider));
        self
    }

    /// Runs the selection: what was selected, or `None` when it was canceled (Esc, or a
    /// click outside every predefined box).
    ///
    /// # Errors
    ///
    /// [`WaySipError::Wayland`] without a compositor, or one lacking a protocol waysip
    /// needs, or when the connection fails; [`WaySipError::Draw`].
    pub fn get(self) -> Result<Option<AreaInfo>, WaySipError> {
        let mut overlay = Overlay::<Canvas>::connect(self.conn)?;
        let outputs = overlay.outputs();
        let backdrops: Vec<Option<Image>> = match &self.background_provider {
            Some(provider) => outputs
                .iter()
                .map(|o| provider(o.screen.get_name()))
                .collect(),
            None => Vec::new(),
        };
        let style = self.style.clone();
        overlay.show(move |index, buffer, size, scale| {
            let backdrop = backdrops.get(index).and_then(Option::as_ref);
            Canvas::new(buffer, size, scale, style.clone(), backdrop).map_err(|e| e.to_string())
        })?;

        let screens = outputs.iter().map(|o| o.screen.clone()).collect();
        let mut selection = Selection::new(self.selection_type, screens)
            .with_aspect_ratio(self.aspect_ratio)
            .with_editing(self.edit_selection, self.confirm_key);
        if let Some(boxes) = self.predefined_boxes {
            selection = selection.with_boxes(boxes);
        }
        #[cfg(feature = "benchmark")]
        {
            selection = selection.with_bench(self.bench);
        }
        let mut selector = Selector::new(selection, outputs, self.style);
        let ran = crate::ui::run(&mut overlay, &mut selector);
        let info = selector.area_info();
        overlay.close();
        ran.map(|()| info)
    }
}

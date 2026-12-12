//! A Wayland area selection overlay, like slurp: [`WaySip`] shows a layer-shell surface on
//! every output and returns the area, point or output the user picks.
//!
//! It is the frontend over three crates: `waysip-core` decides what input selects,
//! `waysip-gui-ui` draws the overlay, `waysip-wayland` talks to the compositor. Here, `ui`
//! runs the loop over the compositor (a port), and `screens::selector` holds the screen:
//! its state, what each output shows (the view model), and drawing that (the view).

pub mod error;

mod screens;
#[cfg(test)]
mod testing;
mod ui;
mod waysip;

pub use error::WaySipError;
pub use waysip::{BackgroundProvider, WaySip};
pub use waysip_core::{
    AreaInfo, BoxInfo, Color, Image, Position, ScreenInfo, SelectionType, Size, Style,
};
pub use waysip_wayland::Connection;

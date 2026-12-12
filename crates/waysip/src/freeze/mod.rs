//! Captures a screenshot of every output (via `libwayshot`) so it can be
//! used as the static backdrop for the selection overlay, giving the effect
//! of a frozen screen while selecting.

use std::cell::RefCell;
use std::collections::HashMap;

use waysip_app::Image;

#[cfg(test)]
mod tests;

/// Takes a screenshot of every output up front and returns a
/// [`waysip_app::BackgroundProvider`]-compatible closure that hands out the
/// image captured for an output, by name (once each).
///
/// Returns `None` (falling back to the normal, non-frozen overlay) if the
/// screenshot backend itself couldn't be initialised.
pub fn capture_backgrounds() -> Option<impl Fn(&str) -> Option<Image> + 'static> {
    let wayshot_conn = match libwayshot::WayshotConnection::new() {
        Ok(conn) => conn,
        Err(e) => {
            eprintln!("Warning: freeze: failed to initialize screenshot backend: {e}");
            return None;
        }
    };

    let mut backgrounds: HashMap<String, Image> = HashMap::new();
    for output_info in wayshot_conn.get_all_outputs() {
        let image = match wayshot_conn.screenshot_single_output(output_info, false) {
            Ok(image) => image,
            Err(e) => {
                eprintln!(
                    "Warning: freeze: failed to capture output {}: {e}",
                    output_info.name
                );
                continue;
            }
        };
        match to_image(image) {
            Some(image) => {
                backgrounds.insert(output_info.name.clone(), image);
            }
            None => {
                eprintln!(
                    "Warning: freeze: failed to convert screenshot for output {}",
                    output_info.name
                );
            }
        }
    }

    let backgrounds = RefCell::new(backgrounds);
    Some(move |name: &str| backgrounds.borrow_mut().remove(name))
}

/// The screenshot as waysip-app's image: premultiplied ARGB, `None` when empty.
pub(crate) fn to_image(image: image::DynamicImage) -> Option<Image> {
    // `into_rgba8` takes the buffer as is when it already is RGBA8.
    let rgba = image.into_rgba8();
    Image::from_rgba(rgba.width(), rgba.height(), rgba.as_raw())
}

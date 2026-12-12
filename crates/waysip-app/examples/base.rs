//! Runs an area selection with a few style options and prints the result.

use waysip_app::{Color, Connection, SelectionType, WaySip};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let connection = Connection::connect_to_env()?;
    let selected = WaySip::new()
        .with_connection(connection)
        .with_selection_type(SelectionType::Area)
        .with_background_color(Color::default())
        .with_foreground_color(Color::default())
        .with_border_text_color(Color::default())
        .with_box_color(Color::default())
        .with_border_weight(2.0)
        .with_font_size(12)
        .with_font_name("Sans".to_string())
        .with_predefined_boxes(Vec::new())
        .with_aspect_ratio(16.0, 9.0)
        .get()?;
    println!("{selected:?}");
    Ok(())
}

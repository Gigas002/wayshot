use super::*;

#[test]
fn the_builder_sets_the_mode_and_the_style() {
    let opaque = |r, g, b| Color { r, g, b, a: 1.0 };
    let sip = WaySip::new()
        .with_selection_type(SelectionType::Point)
        .with_background_color(opaque(1.0, 0.0, 0.0))
        .with_foreground_color(opaque(0.0, 1.0, 0.0))
        .with_border_text_color(opaque(0.0, 0.0, 1.0))
        .with_box_color(opaque(1.0, 1.0, 1.0))
        .with_border_weight(2.5)
        .with_font_size(20)
        .with_font_name("Mono".to_string());
    assert_eq!(sip.selection_type, SelectionType::Point);
    assert_eq!(sip.style.background_color, opaque(1.0, 0.0, 0.0));
    assert_eq!(sip.style.foreground_color, opaque(0.0, 1.0, 0.0));
    assert_eq!(sip.style.border_text_color, opaque(0.0, 0.0, 1.0));
    assert_eq!(sip.style.box_color, opaque(1.0, 1.0, 1.0));
    assert_eq!(sip.style.border_weight, 2.5);
    assert_eq!(sip.style.font_size, 20);
    assert_eq!(sip.style.font_name, "Mono");
}

#[test]
fn the_builder_sets_boxes_and_the_aspect_ratio() {
    let boxes = vec![BoxInfo::get_box_from_str("0,0 10x10").unwrap()];
    let sip = WaySip::new()
        .with_predefined_boxes(boxes)
        .with_aspect_ratio(16.0, 9.0);
    assert_eq!(sip.predefined_boxes.as_ref().map(Vec::len), Some(1));
    assert_eq!(sip.aspect_ratio, Some((16.0, 9.0)));
}

#[test]
fn editing_is_off_until_asked() {
    let sip = WaySip::new();
    assert!(!sip.edit_selection);
    assert!(sip.confirm_key.is_none());
    let sip = WaySip::new().with_edit_selection().with_confirm_key(15);
    assert!(sip.edit_selection);
    assert_eq!(sip.confirm_key, Some(15));
}

#[test]
fn the_backdrops_come_by_output_name() {
    let sip = WaySip::new().with_background_provider(|name| {
        (name == "DP-1").then(|| Image::new(1, 1, vec![0xff00_0000]).unwrap())
    });
    let provider = sip.background_provider.as_ref().unwrap();
    assert!(provider("DP-1").is_some());
    assert!(provider("DP-2").is_none());
}

#[test]
fn debug_shows_the_settings() {
    let sip = WaySip::new().with_edit_selection().with_confirm_key(5);
    let debug = format!("{sip:?}");
    assert!(debug.contains("WaySip"));
    assert!(debug.contains("edit_selection: true"));
    assert!(debug.contains("background_provider: false"));
}

#[cfg(feature = "benchmark")]
#[test]
fn the_builder_sets_bench() {
    assert!(WaySip::new().with_bench().bench);
}

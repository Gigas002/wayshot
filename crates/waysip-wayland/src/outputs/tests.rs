use super::*;

#[test]
fn an_output_is_known_once_its_logical_size_is() {
    let info = from_parts(
        Some("DP-1".to_string()),
        Some("A monitor".to_string()),
        Some((2560, 1440)),
        0,
        Some((1920, 0)),
        Some((1280, 720)),
    )
    .unwrap();
    assert_eq!(info.screen.get_name(), "DP-1");
    assert_eq!(info.screen.get_description(), "A monitor");
    assert_eq!(info.screen.get_size(), Size::from((1280, 720)));
    assert_eq!(info.screen.get_wloutput_size(), Size::from((2560, 1440)));
    assert_eq!(info.screen.get_position(), Position { x: 1920, y: 0 });
    assert_eq!(info.scale, 1, "at least 1");
}

#[test]
fn an_output_without_a_logical_size_is_not_known_yet() {
    let described = |size| from_parts(Some("DP-1".to_string()), None, None, 1, None, size);
    assert_eq!(described(None), None);
    assert_eq!(described(Some((0, 720))), None);
    assert_eq!(described(Some((1280, 0))), None);
}

#[test]
fn what_was_not_sent_is_empty() {
    let info = from_parts(None, None, None, 2, None, Some((640, 360))).unwrap();
    assert_eq!(info.screen.get_name(), "");
    assert_eq!(info.screen.get_description(), "");
    assert_eq!(info.screen.get_position(), Position { x: 0, y: 0 });
    assert_eq!(info.screen.get_wloutput_size(), Size::from((0, 0)));
    assert_eq!(info.scale, 2);
}

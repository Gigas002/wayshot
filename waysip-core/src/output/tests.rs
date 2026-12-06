use super::*;

#[test]
fn the_getters_read_the_fields() {
    let screen = ScreenInfo {
        position: Position { x: 1280, y: 0 },
        screen_size: Size {
            width: 640,
            height: 360,
        },
        output_size: Size {
            width: 1280,
            height: 720,
        },
        name: "DP-2".to_string(),
        description: "A monitor".to_string(),
    };
    assert_eq!(screen.get_position(), Position { x: 1280, y: 0 });
    assert_eq!(screen.get_size(), Size::from((640, 360)));
    assert_eq!(screen.get_wloutput_size(), Size::from((1280, 720)));
    assert_eq!(screen.get_name(), "DP-2");
    assert_eq!(screen.get_description(), "A monitor");
}

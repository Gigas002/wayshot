use super::*;

#[test]
fn the_messages_say_what_failed() {
    let err = WaySipError::from(WaylandError::Connect("no WAYLAND_DISPLAY".to_string()));
    assert_eq!(
        err.to_string(),
        "cannot connect to the compositor: no WAYLAND_DISPLAY"
    );
    let err = WaySipError::from(DrawError::InvalidSize {
        width: -1,
        height: 1,
    });
    assert!(
        err.to_string().starts_with("cannot draw the overlay: "),
        "{err}"
    );
}

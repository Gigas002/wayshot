use super::*;

#[test]
fn the_messages_name_their_input() {
    let err = WaylandError::Buffer {
        width: 10,
        height: -1,
        source: std::io::Error::other("too big"),
    };
    assert_eq!(err.to_string(), "cannot make a 10x-1 buffer: too big");
    let err = WaylandError::Canvas {
        output: 1,
        reason: "no font".to_string(),
    };
    assert_eq!(err.to_string(), "cannot draw on output 1: no font");
}

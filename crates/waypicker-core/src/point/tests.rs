use super::parse_point;
use crate::{Error, Position};

#[test]
fn a_point_is_x_comma_y() {
    assert_eq!(parse_point("10,20"), Ok(Position { x: 10, y: 20 }));
    assert_eq!(parse_point(" -5,7\n"), Ok(Position { x: -5, y: 7 }));
}

#[test]
fn a_geometry_gives_its_top_left_corner() {
    assert_eq!(parse_point("10,20 1x1\n"), Ok(Position { x: 10, y: 20 }));
    assert_eq!(parse_point("3,4 30x40"), Ok(Position { x: 3, y: 4 }));
}

#[test]
fn errors_name_the_bad_input() {
    for (text, part) in [
        ("", "''"),
        ("10", "'10'"),
        ("a,2", "'a'"),
        ("1,b", "'b'"),
        ("1,2 3x4 label", "'label'"),
    ] {
        let err = parse_point(text).unwrap_err();
        assert!(matches!(err, Error::InvalidPoint(_)));
        assert!(err.to_string().contains(part), "{text:?}: {err}");
    }
}

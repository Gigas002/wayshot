use super::*;

#[test]
fn size_from_tuple() {
    let size: Size = (10, 20).into();
    assert_eq!(
        size,
        Size {
            width: 10,
            height: 20
        }
    );
}

#[test]
fn a_box_is_its_corner_and_size() {
    let b = BoxInfo::get_box_from_str("10,20 100x50").unwrap();
    assert_eq!(
        (b.start_x, b.start_y, b.end_x, b.end_y),
        (10.0, 20.0, 110.0, 70.0)
    );
}

#[test]
fn a_box_without_a_space_is_one_word() {
    let err = BoxInfo::get_box_from_str("10,20100x50").unwrap_err();
    assert!(matches!(err, BoxInfoError::InvalidBoxString(_)));
    assert_eq!(
        err.to_string(),
        "Invalid string format for Box `10,20100x50`, expected `x,y WIDTHxHEIGHT`"
    );
}

#[test]
fn a_box_needs_a_comma_and_an_x() {
    assert!(matches!(
        BoxInfo::get_box_from_str("1020 100x50"),
        Err(BoxInfoError::InvalidBoxCoordsString(_))
    ));
    assert!(matches!(
        BoxInfo::get_box_from_str("10,20 10050"),
        Err(BoxInfoError::InvalidBoxSizeString(_))
    ));
}

#[test]
fn a_box_needs_numbers() {
    let err = BoxInfo::get_box_from_str("a,20 100x50").unwrap_err();
    assert!(matches!(err, BoxInfoError::ParseFloatError(_)));
}

/// slurp's input format allows a label after the size (`swaymsg -t get_tree | jq ... |
/// slurp` scripts emit window titles there); waysip failed on it with "invalid float
/// literal".
#[test]
fn a_box_ignores_a_label_and_extra_whitespace() {
    let b = BoxInfo::get_box_from_str("  10,20   100x50 Firefox — Mozilla  ").unwrap();
    assert_eq!(
        (b.start_x, b.start_y, b.end_x, b.end_y),
        (10.0, 20.0, 110.0, 70.0)
    );
}

#[test]
fn a_box_contains_its_edges_only() {
    let b = BoxInfo::get_box_from_str("10,20 100x50").unwrap();
    let at = |x, y| Position { x, y };
    assert!(b.contains(at(10.0, 20.0)));
    assert!(b.contains(at(110.0, 70.0)));
    assert!(!b.contains(at(9.9, 30.0)));
    assert!(!b.contains(at(50.0, 70.1)));
}

/// Non-finite values (`NaN`, `inf`) and negative sizes used to parse as boxes.
#[test]
fn a_box_rejects_non_finite_and_negative_sizes() {
    for bad in [
        "NaN,0 100x50",
        "0,inf 100x50",
        "0,0 NaNx50",
        "0,0 100xinf",
        "0,0 -10x50",
        "0,0 10x-50",
    ] {
        assert!(
            matches!(
                BoxInfo::get_box_from_str(bad),
                Err(BoxInfoError::InvalidBoxString(_))
            ),
            "{bad}"
        );
    }
}

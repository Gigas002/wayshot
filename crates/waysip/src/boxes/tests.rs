use super::*;

/// A trailing blank line (`printf '...\n\n'`, or a here-doc) failed the whole list with
/// "Invalid string format for Box ``".
#[test]
fn blank_lines_are_skipped() {
    let boxes = parse("100,100 400x200\n\n  \n700,300 300x500 label\n\n").unwrap();
    assert_eq!(boxes.len(), 2);
    assert_eq!(boxes[1].end_y, 800.0);
}

#[test]
fn a_line_that_isnt_a_box_fails_the_list() {
    let err = parse("100,100 400x200\nnot a box\n").unwrap_err();
    assert_eq!(
        err.to_string(),
        "Invalid box: invalid geometry: expected 'x,y', got 'not'"
    );
}

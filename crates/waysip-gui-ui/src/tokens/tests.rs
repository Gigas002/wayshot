use super::*;

#[test]
fn handles_grow_with_the_border_from_five() {
    let mut style = Style::default();
    assert_eq!(handle_radius(&style), 5.0);
    style.border_weight = 4.0;
    assert_eq!(handle_radius(&style), 12.0);
}

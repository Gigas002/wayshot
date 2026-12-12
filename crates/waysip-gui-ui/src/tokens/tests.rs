use super::*;

#[test]
fn handles_grow_with_the_border_from_five() {
    let mut style = Style::default();
    assert_eq!(handle_radius(&style), 5.0);
    style.border_weight = 4.0;
    assert_eq!(handle_radius(&style), 12.0);
}

#[test]
fn the_margin_covers_the_handles_when_shown() {
    let mut style = Style::default();
    assert_eq!(border_margin(&style, false), 3.0);
    assert_eq!(border_margin(&style, true), 7.0);
    style.border_weight = 4.0;
    assert_eq!(border_margin(&style, false), 6.0);
    assert_eq!(border_margin(&style, true), 14.0);
}

use super::*;

#[test]
fn the_label_stays_on_the_surface() {
    // Room below-right: 10 px from the corner.
    assert_eq!(
        label_origin([10.0, 10.0, 50.0, 50.0], (40, 12), (200, 200)),
        (60.0, 60.0)
    );
    // At the bottom-right edge: pulled back in.
    assert_eq!(
        label_origin([150.0, 150.0, 199.0, 199.0], (40, 12), (200, 200)),
        (158.0, 186.0)
    );
    // Wider than the surface: pinned to the left edge.
    assert_eq!(
        label_origin([0.0, 0.0, 10.0, 10.0], (400, 12), (200, 200)),
        (0.0, 20.0)
    );
}

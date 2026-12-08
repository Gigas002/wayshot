use super::*;

#[test]
fn quarter_turns_swap_dimensions_and_compute_hidpi_scale_correctly() {
    let mode = Size {
        width: 1920,
        height: 1080,
    };
    let portrait_logical = Size {
        width: 540,
        height: 960,
    };
    assert_eq!(
        Transform::Rotate90.rotated_size(mode),
        Size {
            width: 1080,
            height: 1920
        }
    );
    assert_eq!(
        Transform::Rotate90.output_scale(mode, portrait_logical),
        2.0
    );
    assert_eq!(
        Transform::Rotate270.output_scale(mode, portrait_logical),
        2.0
    );
    assert_eq!(
        Transform::Normal.output_scale(
            mode,
            Size {
                width: 960,
                height: 540
            }
        ),
        2.0
    );
    assert_eq!(Transform::Normal.output_scale(mode, Size::default()), 1.0);
}

#[test]
fn all_eight_transforms_map_every_pixel_bijectively() {
    let size = Size {
        width: 3,
        height: 2,
    };
    let all = [
        Transform::Normal,
        Transform::Rotate90,
        Transform::Rotate180,
        Transform::Rotate270,
        Transform::Flipped,
        Transform::Flipped90,
        Transform::Flipped180,
        Transform::Flipped270,
    ];
    for t in all {
        let out = t.rotated_size(size);
        let mut seen = vec![false; (out.width * out.height) as usize];
        for v in 0..size.height {
            for u in 0..size.width {
                let (x, y) = t.map_pixel(u, v, size);
                assert!(
                    x < out.width && y < out.height,
                    "{t:?}: ({u},{v})->({x},{y})"
                );
                let idx = (y * out.width + x) as usize;
                assert!(!seen[idx], "duplicate target for {t:?}");
                seen[idx] = true;
            }
        }
        assert!(seen.into_iter().all(|s| s), "missed pixel for {t:?}");
    }
}

/// Regression: direct callers passing degenerate zero sizes or out-of-bounds coordinates
/// previously panicked with arithmetic underflow.
#[test]
fn map_pixel_does_not_underflow_on_degenerate_size() {
    for t in [
        Transform::Normal,
        Transform::Rotate90,
        Transform::Rotate180,
        Transform::Rotate270,
        Transform::Flipped,
        Transform::Flipped90,
        Transform::Flipped180,
        Transform::Flipped270,
    ] {
        let _ = t.map_pixel(0, 0, Size::default());
        let _ = t.map_pixel(
            10,
            10,
            Size {
                width: 2,
                height: 2,
            },
        );
    }
}

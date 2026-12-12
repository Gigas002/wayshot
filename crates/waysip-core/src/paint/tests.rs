use super::*;

fn r(x: i32, y: i32, width: i32, height: i32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

/// The paint at `(x, y)` of `painted`, checking no two rectangles cover it.
fn at<P: Copy>(painted: &[(Rect, P)], (x, y): (i32, i32)) -> Option<P> {
    let hits: Vec<P> = painted
        .iter()
        .filter(|(rect, _)| {
            (rect.x..rect.right()).contains(&x) && (rect.y..rect.bottom()).contains(&y)
        })
        .map(|&(_, p)| p)
        .collect();
    assert!(
        hits.len() <= 1,
        "({x}, {y}) is covered {} times",
        hits.len()
    );
    hits.first().copied()
}

#[test]
fn a_hole_leaves_four_pieces_around_it() {
    let pieces = r(0, 0, 10, 10).subtract(&r(3, 4, 2, 2));
    assert_eq!(
        pieces,
        [r(0, 0, 10, 4), r(0, 6, 10, 4), r(0, 4, 3, 2), r(5, 4, 5, 2)]
    );
}

#[test]
fn a_hole_at_an_edge_or_outside_leaves_less() {
    assert_eq!(
        r(0, 0, 10, 10).subtract(&r(-5, -5, 20, 8)),
        [r(0, 3, 10, 7)]
    );
    assert_eq!(
        r(0, 0, 10, 10).subtract(&r(20, 20, 2, 2)),
        [r(0, 0, 10, 10)]
    );
    assert_eq!(r(0, 0, 10, 10).subtract(&r(-1, -1, 12, 12)), []);
}

#[test]
fn later_fills_replace_earlier_ones_everywhere() {
    let area = r(0, 0, 20, 20);
    let painted = paint(
        area,
        [(area, 'b'), (r(2, 2, 10, 10), 'x'), (r(8, 8, 10, 10), 's')],
    );
    for y in 0..20 {
        for x in 0..20 {
            let expected = if (8..18).contains(&x) && (8..18).contains(&y) {
                's'
            } else if (2..12).contains(&x) && (2..12).contains(&y) {
                'x'
            } else {
                'b'
            };
            assert_eq!(at(&painted, (x, y)), Some(expected), "at ({x}, {y})");
        }
    }
}

#[test]
fn fills_are_kept_inside_the_area() {
    let painted = paint(
        r(0, 0, 10, 10),
        [(r(-5, -5, 8, 30), 'a'), (r(20, 0, 5, 5), 'b')],
    );
    assert_eq!(painted, [(r(0, 0, 3, 10), 'a')]);
}

#[test]
fn corners_in_any_order_make_the_same_rect() {
    assert_eq!(Rect::from_corners((5, 7), (1, 2)), r(1, 2, 4, 5));
    assert!(Rect::from_corners((3, 3), (3, 9)).is_empty());
}

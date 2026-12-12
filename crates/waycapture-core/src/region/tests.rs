use super::*;

fn logical(x: i32, y: i32, width: u32, height: u32) -> LogicalRegion {
    LogicalRegion {
        inner: Region {
            position: Position { x, y },
            size: Size { width, height },
        },
    }
}

#[test]
fn embedded_region_clips_overlapping_viewport_and_converts_back() {
    let screen = logical(1920, 0, 1920, 1080);
    let viewport = logical(1800, 100, 400, 300);
    let embedded = EmbeddedRegion::new(viewport, screen).unwrap();
    assert_eq!(embedded.inner.position, Position { x: 0, y: 100 });
    assert_eq!(
        embedded.inner.size,
        Size {
            width: 280,
            height: 300
        }
    );
    assert_eq!(embedded.logical(), logical(1920, 100, 280, 300));
}

#[test]
fn embedded_region_returns_none_when_disjoint_or_touching_edge() {
    let screen = logical(0, 0, 1920, 1080);
    assert!(EmbeddedRegion::new(logical(1920, 0, 100, 100), screen).is_none());
    assert!(EmbeddedRegion::new(logical(-100, 0, 100, 100), screen).is_none());
}

#[test]
fn bounding_box_spans_multiple_outputs_and_rejects_empty() {
    assert_eq!(bounding_box(&[]), Err(CoreError::NoOutputs));
    let bb = bounding_box(&[logical(-1920, 100, 1920, 1080), logical(0, 0, 1280, 720)]).unwrap();
    assert_eq!(bb, logical(-1920, 0, 3200, 1180));

    // Regression: extreme spans exceeding u32::MAX previously truncated via `as u32`.
    let extreme =
        bounding_box(&[logical(i32::MIN, 0, 100, 10), logical(i32::MAX, 0, 100, 10)]).unwrap();
    assert_eq!(extreme.inner.size.width, u32::MAX);
}

#[test]
fn physical_crop_scales_and_clamps_to_physical_bounds() {
    let screen = logical(0, 0, 960, 540);
    let embedded = EmbeddedRegion::new(logical(100, 50, 200, 100), screen).unwrap();
    let crop = physical_crop(
        &embedded,
        Size {
            width: 1920,
            height: 1080,
        },
    )
    .unwrap();
    assert_eq!(
        crop,
        Region {
            position: Position { x: 200, y: 100 },
            size: Size {
                width: 400,
                height: 200
            },
        }
    );
    assert!(
        physical_crop(
            &EmbeddedRegion {
                relative_to: logical(0, 0, 0, 0),
                inner: Region::default(),
            },
            Size {
                width: 100,
                height: 100
            }
        )
        .is_none()
    );
}

#[test]
fn parse_slurp_geometry_handles_valid_negative_and_invalid_inputs() {
    assert_eq!(
        parse_slurp_geometry("100,200 300x400").unwrap(),
        logical(100, 200, 300, 400)
    );
    assert_eq!(
        parse_slurp_geometry("  -1920,-10   1920x1080  ").unwrap(),
        logical(-1920, -10, 1920, 1080)
    );
    for bad in [
        "",
        "   ",
        "100,200",
        "100 200x300",
        "100,200 300",
        "a,200 300x400",
        "100,b 300x400",
        "100,200 cx400",
        "100,200 300xd",
        "100,200 0x400",
        "100,200 300x0",
        "100,200 300x400 a label",
    ] {
        assert!(parse_slurp_geometry(bad).is_err(), "{bad}");
    }
}

#[test]
fn display_formats_match_expected_text() {
    let r = logical(10, 20, 300, 400);
    assert_eq!(r.to_string(), "(10, 20) (300x400)");
    let e = EmbeddedRegion::new(logical(10, 20, 50, 60), r).unwrap();
    assert_eq!(
        e.to_string(),
        "(0, 0) (50x60) relative to (10, 20) (300x400)"
    );
}

#[test]
fn a_size_comes_from_a_tuple_and_a_position_takes_floats() {
    let size: Size<i32> = (10, -20).into();
    assert_eq!(
        size,
        Size {
            width: 10,
            height: -20
        }
    );
    let pointer = Position { x: 0.5, y: 1.25 };
    assert_eq!((pointer.x, pointer.y), (0.5, 1.25));
}

#[test]
fn a_slurp_geometry_splits_into_its_words_and_label() {
    let parts = split_slurp_geometry("  10,-20  30x40   Firefox — a page ").unwrap();
    assert_eq!(
        parts,
        SlurpParts {
            x: "10",
            y: "-20",
            width: "30",
            height: "40",
            label: "Firefox — a page",
        }
    );
    assert_eq!(split_slurp_geometry("1,2 3x4").unwrap().label, "");
}

#[test]
fn a_slurp_geometry_names_what_it_misses() {
    let message = |s| split_slurp_geometry(s).unwrap_err().to_string();
    assert!(message("10,20").contains("expected 'x,y widthxheight', got '10,20'"));
    assert!(message("10 20x30").contains("expected 'x,y', got '10'"));
    assert!(message("10,20 30").contains("expected 'widthxheight', got '30'"));
}

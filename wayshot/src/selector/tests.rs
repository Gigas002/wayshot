use super::waysip_to_region;

#[test]
fn waysip_to_region_converts_positive_size() {
    let size = libwaysip::Size {
        width: 100,
        height: 50,
    };
    let position = libwaysip::Position { x: 5, y: -5 };
    let region = waysip_to_region(size, position).expect("valid size should convert");
    assert_eq!(region.inner.size.width, 100);
    assert_eq!(region.inner.size.height, 50);
    assert_eq!(region.inner.position.x, 5);
    assert_eq!(region.inner.position.y, -5);
}

#[test]
fn waysip_to_region_rejects_negative_width_or_height() {
    let position = libwaysip::Position { x: 0, y: 0 };
    assert!(
        waysip_to_region(
            libwaysip::Size {
                width: -1,
                height: 50
            },
            position
        )
        .is_err()
    );
    assert!(
        waysip_to_region(
            libwaysip::Size {
                width: 10,
                height: -1
            },
            position
        )
        .is_err()
    );
}
